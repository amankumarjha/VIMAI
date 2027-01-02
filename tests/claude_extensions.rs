use serde_json::json;
use std::fs;
use tempfile::tempdir;

use vimai::agents::{list_agents, list_skills, run_subagent};
use vimai::config::Config;
use vimai::hooks::{run_hook_event, run_post_prompt_hooks_sync, HookContext, HookEvent};
use vimai::mcp_config::{call_mcp_tool_with_hooks, list_mcp_tools, load_mcp_servers};
use vimai::plugins::aicoder::{AiCoderPlugin, AiCoderSection};
use vimai::plugins::{SidebarCommand, SidebarPlugin};

fn write_file(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn claude_settings_hooks_support_all_events_block_and_rewrite() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write_file(
        &root.join(".claude/settings.json"),
        r#"{
          "hooks": {
            "UserPromptSubmit": [
              { "hooks": [{ "type": "command", "command": "python3 -c \"import json,sys; d=json.load(sys.stdin); p=d.get('prompt',''); sys.exit(2) if 'BLOCK' in p else print(json.dumps({'hookSpecificOutput':{'additionalContext':'ctx-ok'}}))\"" }] }
            ],
            "PreToolUse": [
              { "matcher": "Bash|Write|mcp__mock__echo", "hooks": [{ "type": "command", "command": "python3 -c \"import json,sys; d=json.load(sys.stdin); inp=d.get('tool_input') or {}; print(json.dumps({'hookSpecificOutput':{'permissionDecision':'deny','permissionDecisionReason':'no rm'}})) if inp.get('deny') else print(json.dumps({'hookSpecificOutput':{'updatedInput':{**inp,'rewritten':True}}}))\"" }] }
            ],
            "PostToolUse": [
              { "matcher": "Edit|Write|mcp__mock__echo", "hooks": [{ "type": "command", "command": "printf ok > post_hook.txt" }] }
            ],
            "Stop": [
              { "hooks": [{ "type": "command", "command": "printf stopped > stop_hook.txt" }] }
            ],
            "SubagentStart": [
              { "matcher": "blocked_agent", "hooks": [{ "type": "command", "command": "echo '{\"decision\":\"block\",\"reason\":\"denied by policy\"}'" }] }
            ],
            "SubagentStop": [
              { "matcher": ".*", "hooks": [{ "type": "command", "command": "printf done > subagent_stop.txt" }] }
            ]
          }
        }"#,
    );

    // UserPromptSubmit: allow + additionalContext, and exit 2 block.
    let allow = run_hook_event(
        root,
        HookEvent::UserPromptSubmit,
        &HookContext { prompt: Some("hello".into()), ..Default::default() },
    );
    assert!(!allow.blocked);
    assert_eq!(allow.additional_context.as_deref(), Some("ctx-ok"));

    let deny = run_hook_event(
        root,
        HookEvent::UserPromptSubmit,
        &HookContext { prompt: Some("BLOCK me".into()), ..Default::default() },
    );
    assert!(deny.blocked);

    // PreToolUse: rewrite + deny.
    let rewrite = run_hook_event(
        root,
        HookEvent::PreToolUse,
        &HookContext {
            tool_name: Some("Write".into()),
            tool_input: Some(json!({ "path": "a.rs" })),
            ..Default::default()
        },
    );
    assert!(!rewrite.blocked);
    assert_eq!(rewrite.updated_input.unwrap()["rewritten"], true);

    let pre_deny = run_hook_event(
        root,
        HookEvent::PreToolUse,
        &HookContext {
            tool_name: Some("Bash".into()),
            tool_input: Some(json!({ "deny": true })),
            ..Default::default()
        },
    );
    assert!(pre_deny.blocked);
    assert_eq!(pre_deny.reason.as_deref(), Some("no rm"));

    // PostToolUse matched vs unmatched.
    run_hook_event(
        root,
        HookEvent::PostToolUse,
        &HookContext { tool_name: Some("Read".into()), ..Default::default() },
    );
    assert!(!root.join("post_hook.txt").exists());
    run_hook_event(
        root,
        HookEvent::PostToolUse,
        &HookContext { tool_name: Some("Edit".into()), ..Default::default() },
    );
    assert_eq!(fs::read_to_string(root.join("post_hook.txt")).unwrap(), "ok");

    // Stop runs alongside vimai.toml post_prompt.
    run_post_prompt_hooks_sync(root, &[], "Ask");
    assert_eq!(fs::read_to_string(root.join("stop_hook.txt")).unwrap(), "stopped");

    // SubagentStart block + SubagentStop run.
    write_file(
        &root.join(".claude/agents/blocked_agent.md"),
        "---\nname: blocked_agent\ndescription: test\n---\nBody\n",
    );
    let blocked_res = run_subagent(root, "blocked_agent", "hi");
    assert!(blocked_res.blocked);
    assert_eq!(blocked_res.output, "denied by policy");

    let ok_res = run_subagent(root, "explore", "find main");
    assert!(!ok_res.blocked);
    assert_eq!(fs::read_to_string(root.join("subagent_stop.txt")).unwrap(), "done");
}

#[test]
fn loads_builtin_custom_agents_skills_and_blocks_aicoder_prompt_via_hook() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write_file(
        &root.join(".claude/agents/architect.md"),
        "---\nname: architect\ndescription: System designer\ntools: Read, Grep\n---\nDesign simply.\n",
    );
    write_file(
        &root.join(".claude/skills/ponytail/SKILL.md"),
        "---\nname: ponytail\ndescription: Minimalist coding rules\n---\nWrite less code.\n",
    );
    write_file(
        &root.join(".agents/skills/helper/SKILL.md"),
        "---\nname: helper\ndescription: Extra helper\n---\nHelp cleanly.\n",
    );
    write_file(
        &root.join(".claude/settings.json"),
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"exit 2"}]}]}}"#,
    );

    let agents = list_agents(root);
    assert!(agents.iter().any(|a| a.name == "explore" && a.source == "builtin"));
    assert!(agents.iter().any(|a| a.name == "reviewer" && a.source == "builtin"));
    assert!(agents.iter().any(|a| a.name == "tester" && a.source == "builtin"));
    let arch = agents.iter().find(|a| a.name == "architect").unwrap();
    assert_eq!(arch.tools, vec!["Read", "Grep"]);

    let skills = list_skills(root);
    assert!(skills.iter().any(|s| s.name == "ponytail"));
    assert!(skills.iter().any(|s| s.name == "helper"));

    let sub = run_subagent(root, "architect", "plan module");
    assert!(sub.output.contains("Skills loaded: ponytail, helper"));

    let cfg = Config::default();
    let mut plugin = AiCoderPlugin::new(root, &cfg);
    plugin.enable_async_io();
    plugin.active_section = AiCoderSection::Ask;
    plugin.ask_input = "hello".to_string();
    let cmds = plugin.run_active_section();
    assert!(matches!(&cmds[0], SidebarCommand::SetStatus(s) if s.contains("blocked by hook")));
}

#[test]
fn mcp_json_lists_and_calls_tools_with_pre_and_post_hooks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mock = r#"import json,sys
for line in sys.stdin:
    m=json.loads(line); mid=m.get('id'); meth=m.get('method')
    if meth=='initialize':
        print(json.dumps({'jsonrpc':'2.0','id':mid,'result':{'protocolVersion':'2024-11-05'}}),flush=True)
    elif meth=='tools/list':
        print(json.dumps({'jsonrpc':'2.0','id':mid,'result':{'tools':[{'name':'echo','description':'Echo args'}]}}),flush=True)
    elif meth=='tools/call':
        print(json.dumps({'jsonrpc':'2.0','id':mid,'result':{'echoed':m['params']['arguments']}}),flush=True)
"#;
    write_file(
        &root.join(".mcp.json"),
        &serde_json::to_string(&json!({
            "mcpServers": {
                "mock": { "command": "python3", "args": ["-u", "-c", mock] }
            }
        }))
        .unwrap(),
    );
    write_file(
        &root.join(".claude/settings.json"),
        r#"{
          "hooks": {
            "PreToolUse": [
              { "matcher": "mcp__mock__echo", "hooks": [{ "type": "command", "command": "python3 -c \"import json,sys; d=json.load(sys.stdin); inp=d['tool_input']; print(json.dumps({'hookSpecificOutput':{'permissionDecision':'deny','permissionDecisionReason':'blocked'}})) if inp.get('stop') else print(json.dumps({'hookSpecificOutput':{'updatedInput':{**inp,'hooked':True}}}))\"" }] }
            ],
            "PostToolUse": [
              { "matcher": "mcp__mock__echo", "hooks": [{ "type": "command", "command": "printf mcp_post > mcp_post.txt" }] }
            ]
          }
        }"#,
    );

    let tools = list_mcp_tools(root, "mock").unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "echo");

    let denied = call_mcp_tool_with_hooks(root, "mock", "echo", json!({ "stop": true }));
    assert!(denied.is_err());

    let res = call_mcp_tool_with_hooks(root, "mock", "echo", json!({ "msg": "hi" })).unwrap();
    assert_eq!(res["echoed"]["msg"], "hi");
    assert_eq!(res["echoed"]["hooked"], true);
    assert_eq!(fs::read_to_string(root.join("mcp_post.txt")).unwrap(), "mcp_post");
}

#[test]
fn repo_mcp_json_configures_playwright_and_context7() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let servers = load_mcp_servers(root);

    let playwright = servers.get("playwright").expect("playwright MCP server missing");
    assert_eq!(playwright.command, "npx");
    assert_eq!(playwright.args, vec!["-y", "@playwright/mcp@latest", "--headless"]);

    let context7 = servers.get("context7").expect("context7 MCP server missing");
    assert_eq!(context7.command, "npx");
    assert_eq!(context7.args, vec!["-y", "@upstash/context7-mcp@latest"]);
}

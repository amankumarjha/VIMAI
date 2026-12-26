use crossterm::event::{KeyCode, KeyModifiers};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::hooks::{run_hook_event_with_mode, run_post_prompt_hooks_sync_with_mode, HookContext, HookEvent};
use vimai::mcp_config::call_mcp_tool_with_mode;
use vimai::plugins::aicoder::custom_flow::execute_graph_snapshot_with_mode;
use vimai::plugins::aicoder::openai::DummyOpenAiClient;
use vimai::flow_canvas::card::{CardKind, CardPayloadKind, ExecutionKind, FlowCard};
use vimai::sandbox::{build_sandbox_args, sandbox_network};
use vimai::trust::{
    evaluate_startup_trust, is_workspace_trusted, revoke_workspace_trust,
    scan_untrusted_exec_sources, trust_workspace, TrustMode,
};

fn write_file(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn detects_untrusted_sources_and_ignores_builtin_flowgraph_only() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    // builtin:flowgraph alone is pure in-process Rust and should not prompt for trust.
    write_file(
        &root.join("vimai.toml"),
        "[hooks]\npost_prompt = [\"builtin:flowgraph\"]\n",
    );
    assert!(scan_untrusted_exec_sources(root).is_empty());

    write_file(
        &root.join(".claude/settings.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo hi > x"}]}]}}"#,
    );
    write_file(
        &root.join(".mcp.json"),
        r#"{"mcpServers":{"demo":{"command":"npx","args":["demo"]}}}"#,
    );
    write_file(
        &root.join("flows/flow_1.json"),
        r#"{"name":"f","cards":[{"id":"c1","payload_kind":"Program","prompt":"echo hi"}]}"#,
    );
    let reasons = scan_untrusted_exec_sources(root);
    assert_eq!(reasons.len(), 3);
    assert!(reasons.iter().any(|r| r.contains(".claude/settings.json")));
    assert!(reasons.iter().any(|r| r.contains(".mcp.json")));
    assert!(reasons.iter().any(|r| r.contains("flows/*.json")));
}

#[test]
fn trust_store_roundtrip_and_startup_popup_transitions() {
    let store_dir = tempdir().unwrap();
    let store_path = store_dir.path().join("trusted_workspaces.json");
    std::env::set_var("VIMAI_TRUST_STORE", &store_path);
    std::env::remove_var("VIMAI_SANDBOX");

    let dir = tempdir().unwrap();
    let root = dir.path();
    write_file(
        &root.join(".claude/settings.json"),
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"echo hi > hook_ran"}]}]}}"#,
    );

    assert!(!is_workspace_trusted(root));
    let (mode, reasons, hooks_trusted) = evaluate_startup_trust(root);
    assert_eq!(mode, TrustMode::Restricted);
    assert!(!hooks_trusted);
    assert!(!reasons.is_empty());

    let mut app = VimaiApp::new(root).unwrap();
    assert!(app.trust_popup.is_visible);
    assert_eq!(app.trust_mode, TrustMode::Restricted);

    // Choose [2 / s] Sandbox mode via popup key handling.
    app.handle_key_event(KeyCode::Char('s'), KeyModifiers::empty());
    assert!(!app.trust_popup.is_visible);
    assert_eq!(app.trust_mode, TrustMode::Sandbox);

    // Re-open popup and trust via [1 / t].
    app.show_trust_popup(reasons);
    app.handle_key_event(KeyCode::Char('t'), KeyModifiers::empty());
    assert_eq!(app.trust_mode, TrustMode::Trusted);
    assert!(app.hooks_trusted);
    assert!(is_workspace_trusted(root));

    // Revoke returns to Restricted and removes from external store.
    app.revoke_current_workspace_trust();
    assert_eq!(app.trust_mode, TrustMode::Restricted);
    assert!(!is_workspace_trusted(root));

    // Direct store helpers also round-trip cleanly.
    trust_workspace(root).unwrap();
    assert!(is_workspace_trusted(root));
    revoke_workspace_trust(root).unwrap();
    assert!(!is_workspace_trusted(root));

    std::env::remove_var("VIMAI_TRUST_STORE");
}

#[test]
fn restricted_mode_blocks_shell_hooks_mcp_and_program_cards_but_allows_builtin_flowgraph() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write_file(&root.join("src/main.rs"), "fn main() {}\n");
    write_file(
        &root.join(".claude/settings.json"),
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"printf ran > blocked.txt"}]}]}}"#,
    );

    let hook_out = run_hook_event_with_mode(
        root,
        HookEvent::UserPromptSubmit,
        &HookContext { prompt: Some("hi".into()), ..Default::default() },
        TrustMode::Restricted,
    );
    assert!(hook_out.blocked);
    assert!(!root.join("blocked.txt").exists());

    let post_out = run_post_prompt_hooks_sync_with_mode(
        root,
        &["builtin:flowgraph".to_string(), "printf ran > post_blocked.txt".to_string()],
        "Ask",
        TrustMode::Restricted,
    );
    assert!(post_out.flowgraph_updated);
    assert!(!post_out.errors.is_empty());
    assert!(!root.join("post_blocked.txt").exists());

    let mcp_err = call_mcp_tool_with_mode(
        root,
        "demo",
        "echo",
        json!({}),
        TrustMode::Restricted,
    );
    assert!(mcp_err.is_err());

    let mut card = FlowCard::new("p1", "Shell", "[TASK]", "⚙", ExecutionKind::Sequential, "", "", 0, 0);
    card.card_kind = CardKind::Task;
    card.payload_kind = CardPayloadKind::Program;
    card.prompt = "printf ran > card_blocked.txt".to_string();
    let outcome = execute_graph_snapshot_with_mode(
        None,
        vec![card],
        vec![],
        Some(root.to_path_buf()),
        DummyOpenAiClient::new(None),
        None,
        TrustMode::Restricted,
    );
    assert!(outcome.last_result.contains("Restricted mode"));
    assert!(!root.join("card_blocked.txt").exists());
}

#[test]
fn sandbox_args_mount_only_workspace_and_drop_host_network() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let mut env = HashMap::new();
    env.insert("VIMAI_HOOK_EVENT".to_string(), "Stop".to_string());
    let cmd = vec!["vimai".to_string()];

    let args = build_sandbox_args(cwd, true, "vimai:sandbox", "none", &cmd, &env, true);
    assert!(args.contains(&"--network=none".to_string()));
    assert!(!args.iter().any(|a| a.contains("network=host")));
    assert!(args.contains(&"--userns=keep-id".to_string()));
    assert!(args.contains(&"VIMAI_SANDBOX=1".to_string()));
    assert!(args.contains(&"HOME=/tmp/vimai-home".to_string()));
    // Exactly one bind mount: the workspace folder itself (never $HOME).
    let mounts: Vec<&String> = args.iter().filter(|a| a.contains(":z") || (a.contains(':') && a.starts_with('/'))).collect();
    assert_eq!(mounts.len(), 1);
    assert_eq!(mounts[0], &format!("{}:{}:z", cwd.display(), cwd.display()));

    std::env::set_var("VIMAI_SANDBOX_NETWORK", "host");
    assert!(sandbox_network().is_err());
    std::env::remove_var("VIMAI_SANDBOX_NETWORK");
}

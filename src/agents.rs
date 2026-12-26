use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::hooks::{run_hook_event, HookContext, HookEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDef {
    pub name: String,
    pub description: String,
    pub tools: Vec<String>,
    pub model: Option<String>,
    pub system_prompt: String,
    pub source: String, // "builtin" or relative path under .claude/agents/
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDef {
    pub name: String,
    pub description: String,
    pub body: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubagentRunResult {
    pub agent: String,
    pub blocked: bool,
    pub output: String,
    pub errors: Vec<String>,
}

fn parse_frontmatter(raw: &str) -> (HashMap<String, String>, String) {
    let trimmed = raw.trim_start();
    if !trimmed.starts_with("---") {
        return (HashMap::new(), raw.trim().to_string());
    }
    let after_open = &trimmed[3..];
    let Some(close_idx) = after_open.find("\n---") else {
        return (HashMap::new(), raw.trim().to_string());
    };
    let header = &after_open[..close_idx];
    let body = after_open[close_idx + 4..].trim().to_string();
    let mut meta = HashMap::new();
    for line in header.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            meta.insert(k.trim().to_lowercase(), val);
        }
    }
    (meta, body)
}

fn builtin_agents() -> Vec<AgentDef> {
    vec![
        AgentDef {
            name: "explore".to_string(),
            description: "Fast read-only codebase explorer".to_string(),
            tools: vec!["Read".to_string(), "Glob".to_string(), "Grep".to_string()],
            model: None,
            system_prompt: "Search and summarize codebase structure without modifying files.".to_string(),
            source: "builtin".to_string(),
        },
        AgentDef {
            name: "reviewer".to_string(),
            description: "Reviews changes for bugs, security, and minimalism".to_string(),
            tools: vec!["Read".to_string(), "Grep".to_string()],
            model: None,
            system_prompt: "Review code for correctness, validation, security, and unnecessary complexity.".to_string(),
            source: "builtin".to_string(),
        },
        AgentDef {
            name: "tester".to_string(),
            description: "Audits test coverage and runs verification checks".to_string(),
            tools: vec!["Read".to_string(), "Bash".to_string()],
            model: None,
            system_prompt: "Verify edge cases and unit test coverage without altering source behavior.".to_string(),
            source: "builtin".to_string(),
        },
    ]
}

/// Lists built-in subagents plus custom markdown agents defined in `.claude/agents/*.md`.
pub fn list_agents(cwd: &Path) -> Vec<AgentDef> {
    let mut agents = builtin_agents();
    let dir = cwd.join(".claude/agents");
    let Ok(entries) = fs::read_dir(&dir) else {
        return agents;
    };
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    files.sort();
    for path in files {
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let (meta, body) = parse_frontmatter(&raw);
        let fallback_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("custom")
            .to_string();
        let name = meta.get("name").cloned().filter(|s| !s.is_empty()).unwrap_or(fallback_name);
        let description = meta.get("description").cloned().unwrap_or_default();
        let tools = meta
            .get("tools")
            .map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let model = meta.get("model").cloned().filter(|s| !s.is_empty());
        let source = path
            .strip_prefix(cwd)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        agents.retain(|a| a.name != name);
        agents.push(AgentDef {
            name,
            description,
            tools,
            model,
            system_prompt: body,
            source,
        });
    }
    agents
}

/// Lists skills (such as Ponytail) from `.claude/skills/*/SKILL.md` and `.agents/skills/*/SKILL.md`.
pub fn list_skills(cwd: &Path) -> Vec<SkillDef> {
    let mut skills = Vec::new();
    for rel_dir in [".claude/skills", ".agents/skills"] {
        let dir = cwd.join(rel_dir);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut subdirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        subdirs.sort();
        for sub in subdirs {
            let skill_file = sub.join("SKILL.md");
            if !skill_file.is_file() {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&skill_file) else {
                continue;
            };
            let (meta, body) = parse_frontmatter(&raw);
            let fallback_name = sub
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("skill")
                .to_string();
            let name = meta.get("name").cloned().filter(|s| !s.is_empty()).unwrap_or(fallback_name);
            let description = meta.get("description").cloned().unwrap_or_default();
            let path = skill_file
                .strip_prefix(cwd)
                .unwrap_or(&skill_file)
                .to_string_lossy()
                .replace('\\', "/");
            skills.retain(|s: &SkillDef| s.name != name);
            skills.push(SkillDef {
                name,
                description,
                body,
                path,
            });
        }
    }
    skills
}

/// Runs a subagent lifecycle wrapped in `SubagentStart` / `SubagentStop` hooks.
/// Note: currently returns a structured stub output rather than invoking a live LLM or tool loop.
pub fn run_subagent(cwd: &Path, agent_name: &str, prompt: &str) -> SubagentRunResult {
    let Some(agent) = list_agents(cwd).into_iter().find(|a| a.name == agent_name) else {
        return SubagentRunResult {
            agent: agent_name.to_string(),
            blocked: true,
            output: format!("Unknown subagent '{}'", agent_name),
            errors: vec![format!("Unknown subagent '{}'", agent_name)],
        };
    };

    let start_outcome = run_hook_event(
        cwd,
        HookEvent::SubagentStart,
        &HookContext {
            agent_name: Some(agent.name.clone()),
            prompt: Some(prompt.to_string()),
            ..Default::default()
        },
    );
    if start_outcome.blocked {
        return SubagentRunResult {
            agent: agent.name,
            blocked: true,
            output: start_outcome
                .reason
                .unwrap_or_else(|| "Blocked by SubagentStart hook".to_string()),
            errors: start_outcome.errors,
        };
    }

    let skills = list_skills(cwd);
    let skill_note = if skills.is_empty() {
        String::new()
    } else {
        format!(
            "\nSkills loaded: {}",
            skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")
        )
    };
    let output = format!(
        "[subagent:{} ({})]\n{}{}\nPrompt: {}",
        agent.name, agent.source, agent.system_prompt, skill_note, prompt
    );

    let stop_outcome = run_hook_event(
        cwd,
        HookEvent::SubagentStop,
        &HookContext {
            agent_name: Some(agent.name.clone()),
            prompt: Some(prompt.to_string()),
            tool_response: Some(serde_json::json!({ "output": output })),
            ..Default::default()
        },
    );
    let mut errors = start_outcome.errors;
    errors.extend(stop_outcome.errors);
    SubagentRunResult {
        agent: agent.name,
        blocked: stop_outcome.blocked,
        output,
        errors,
    }
}

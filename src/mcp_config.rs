use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::hooks::{run_hook_event, HookContext, HookEvent};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct McpServerSpec {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct McpJsonFile {
    #[serde(default, rename = "mcpServers")]
    mcp_servers: HashMap<String, McpServerSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpToolInfo {
    pub name: String,
    pub description: String,
}

/// Reads MCP server definitions directly from `.mcp.json` in `cwd`.
pub fn load_mcp_servers(cwd: &Path) -> HashMap<String, McpServerSpec> {
    let path = cwd.join(".mcp.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str::<McpJsonFile>(&raw)
        .map(|f| f.mcp_servers)
        .unwrap_or_default()
}

struct StdioSession {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl StdioSession {
    fn open(cwd: &Path, spec: &McpServerSpec) -> Result<Self, String> {
        let mut child = Command::new(&spec.command)
            .args(&spec.args)
            .envs(&spec.env)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to launch MCP '{}': {}", spec.command, e))?;
        let stdin = child.stdin.take().ok_or("MCP stdin unavailable")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("MCP stdout unavailable")?);
        let mut session = Self { child, stdin, stdout };
        session.request(
            1,
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "vimai", "version": env!("CARGO_PKG_VERSION") }
            }),
        )?;
        session.send(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
            "params": {}
        }))?;
        Ok(session)
    }

    fn send(&mut self, msg: &Value) -> Result<(), String> {
        let line = msg.to_string();
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.write_all(b"\n"))
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("MCP write failed: {}", e))
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Result<Value, String> {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        let mut line = String::new();
        loop {
            line.clear();
            let n = self
                .stdout
                .read_line(&mut line)
                .map_err(|e| format!("MCP read failed: {}", e))?;
            if n == 0 {
                return Err("MCP server closed stdout".to_string());
            }
            let Ok(val) = serde_json::from_str::<Value>(line.trim()) else {
                continue;
            };
            if val.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(err) = val.get("error") {
                return Err(format!("MCP error: {}", err));
            }
            return Ok(val.get("result").cloned().unwrap_or(Value::Null));
        }
    }
}

impl Drop for StdioSession {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// Connects to `server_name` from `.mcp.json` and lists its available MCP tools.
pub fn list_mcp_tools(cwd: &Path, server_name: &str) -> Result<Vec<McpToolInfo>, String> {
    let servers = load_mcp_servers(cwd);
    let spec = servers
        .get(server_name)
        .ok_or_else(|| format!("MCP server '{}' not found in .mcp.json", server_name))?;
    let mut session = StdioSession::open(cwd, spec)?;
    let res = session.request(2, "tools/list", json!({}))?;
    Ok(res
        .get("tools")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    Some(McpToolInfo {
                        name: t.get("name")?.as_str()?.to_string(),
                        description: t
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Calls an MCP tool wrapped in `.claude/settings.json` `PreToolUse` (block/rewrite) and `PostToolUse` hooks.
pub fn call_mcp_tool_with_hooks(
    cwd: &Path,
    server_name: &str,
    tool_name: &str,
    arguments: Value,
) -> Result<Value, String> {
    let hook_tool = format!("mcp__{}__{}", server_name, tool_name);
    let pre = run_hook_event(
        cwd,
        HookEvent::PreToolUse,
        &HookContext {
            tool_name: Some(hook_tool.clone()),
            tool_input: Some(arguments.clone()),
            ..Default::default()
        },
    );
    if pre.blocked {
        return Err(pre
            .reason
            .unwrap_or_else(|| format!("Blocked by PreToolUse hook for {}", hook_tool)));
    }
    let effective_args = pre.updated_input.unwrap_or(arguments);

    let servers = load_mcp_servers(cwd);
    let spec = servers
        .get(server_name)
        .ok_or_else(|| format!("MCP server '{}' not found in .mcp.json", server_name))?;
    let mut session = StdioSession::open(cwd, spec)?;
    let result = session.request(
        2,
        "tools/call",
        json!({ "name": tool_name, "arguments": effective_args }),
    )?;

    let _ = run_hook_event(
        cwd,
        HookEvent::PostToolUse,
        &HookContext {
            tool_name: Some(hook_tool),
            tool_input: Some(effective_args),
            tool_response: Some(result.clone()),
            ..Default::default()
        },
    );
    Ok(result)
}

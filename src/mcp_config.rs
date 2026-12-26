use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::hooks::{HookContext, HookEvent};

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

const MCP_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

struct StdioSession {
    child: Child,
    stdin: ChildStdin,
    stdout_rx: mpsc::Receiver<Result<String, String>>,
    last_stderr: Arc<Mutex<String>>,
}

impl StdioSession {
    fn open(cwd: &Path, spec: &McpServerSpec) -> Result<Self, String> {
        let mut child = Command::new(&spec.command)
            .args(&spec.args)
            .envs(&spec.env)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to launch MCP '{}': {}", spec.command, e))?;
        let stdin = child.stdin.take().ok_or("MCP stdin unavailable")?;
        let stdout = child.stdout.take().ok_or("MCP stdout unavailable")?;
        let stderr = child.stderr.take();

        let (stdout_tx, stdout_rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => {
                        let _ = stdout_tx.send(Err("MCP server closed stdout".to_string()));
                        break;
                    }
                    Ok(_) => {
                        if stdout_tx.send(Ok(line.clone())).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = stdout_tx.send(Err(format!("MCP read failed: {}", e)));
                        break;
                    }
                }
            }
        });

        let last_stderr = Arc::new(Mutex::new(String::new()));
        if let Some(err_pipe) = stderr {
            let stderr_sink = Arc::clone(&last_stderr);
            thread::spawn(move || {
                let reader = BufReader::new(err_pipe);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        if let Ok(mut slot) = stderr_sink.lock() {
                            *slot = trimmed.to_string();
                        }
                    }
                }
            });
        }

        let mut session = Self {
            child,
            stdin,
            stdout_rx,
            last_stderr,
        };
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

    fn stderr_suffix(&self) -> String {
        self.last_stderr
            .lock()
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| format!(" (stderr: {})", s))
            .unwrap_or_default()
    }

    fn send(&mut self, msg: &Value) -> Result<(), String> {
        let line = msg.to_string();
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.write_all(b"\n"))
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("MCP write failed: {}{}", e, self.stderr_suffix()))
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Result<Value, String> {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let raw = self
                .stdout_rx
                .recv_timeout(MCP_REQUEST_TIMEOUT)
                .map_err(|_| {
                    format!(
                        "MCP request '{}' timed out after {}s{}",
                        method,
                        MCP_REQUEST_TIMEOUT.as_secs(),
                        self.stderr_suffix()
                    )
                })??;
            let Ok(val) = serde_json::from_str::<Value>(raw.trim()) else {
                continue;
            };
            if val.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(err) = val.get("error") {
                return Err(format!("MCP error: {}{}", err, self.stderr_suffix()));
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
    call_mcp_tool_with_mode(
        cwd,
        server_name,
        tool_name,
        arguments,
        crate::trust::TrustMode::Trusted,
    )
}

/// Calls an MCP tool under the given workspace `TrustMode` (blocked in `Restricted` mode).
pub fn call_mcp_tool_with_mode(
    cwd: &Path,
    server_name: &str,
    tool_name: &str,
    arguments: Value,
    mode: crate::trust::TrustMode,
) -> Result<Value, String> {
    if mode == crate::trust::TrustMode::Restricted {
        return Err(
            "Workspace not trusted (Restricted mode) — MCP tool call blocked".to_string(),
        );
    }
    let hook_tool = format!("mcp__{}__{}", server_name, tool_name);
    let pre = crate::hooks::run_hook_event_with_mode(
        cwd,
        HookEvent::PreToolUse,
        &HookContext {
            tool_name: Some(hook_tool.clone()),
            tool_input: Some(arguments.clone()),
            ..Default::default()
        },
        mode,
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

    let post = crate::hooks::run_hook_event_with_mode(
        cwd,
        HookEvent::PostToolUse,
        &HookContext {
            tool_name: Some(hook_tool),
            tool_input: Some(effective_args),
            tool_response: Some(result.clone()),
            ..Default::default()
        },
        mode,
    );
    if post.blocked {
        return Err(post
            .reason
            .unwrap_or_else(|| "Blocked by PostToolUse hook".to_string()));
    }
    Ok(result)
}

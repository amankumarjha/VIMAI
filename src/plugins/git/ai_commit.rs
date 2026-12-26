use std::{
    collections::HashMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::config::{Config, ConfigManager};

#[derive(Debug, Clone)]
pub struct AiCommitEndpoint {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub timeout_secs: u64,
    pub use_thinking_model: bool,
}

struct TempBodyFile(PathBuf);

impl TempBodyFile {
    fn create(bytes: &[u8]) -> Result<Self, String> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = env::temp_dir().join(format!(
            ".vimai_ai_commit_{}_{}.json",
            std::process::id(),
            nanos
        ));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&path)
            .map_err(|e| format!("Failed to create request body temp file: {}", e))?;
        file.write_all(bytes)
            .map_err(|e| format!("Failed to write request body: {}", e))?;
        Ok(Self(path))
    }
}

impl Drop for TempBodyFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn validate_http_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Ok(())
    } else {
        Err("OPENAI_BASE_URL must use http:// or https://".to_string())
    }
}

fn escape_curl_config_value(val: &str) -> String {
    val.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], "")
}

fn lookup_binding_or_env(bindings: &HashMap<String, String>, key: &str) -> Option<String> {
    if let Some(v) = bindings.get(key) {
        let trimmed = v.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn resolve_ai_commit_endpoint(
    config: &Config,
    cwd: &Path,
    repo: &Path,
) -> Option<AiCommitEndpoint> {
    let ai_cfg = config.explorer.ai_commit.as_ref()?;
    let mut bindings = ConfigManager::load_env_bindings(cwd);
    if repo != cwd {
        bindings.extend(ConfigManager::load_env_bindings(repo));
    }

    let base_url = lookup_binding_or_env(&bindings, "OPENAI_BASE_URL")
        .unwrap_or_else(|| "https://api.openai.com/v1".to_string());
    validate_http_url(&base_url).ok()?;
    let api_key = lookup_binding_or_env(&bindings, "OPENAI_API_KEY");
    if base_url.contains("api.openai.com") && api_key.is_none() {
        return None;
    }

    let model = if !ai_cfg.model.trim().is_empty() && !ai_cfg.model.starts_with("${env:") {
        ai_cfg.model.clone()
    } else {
        lookup_binding_or_env(&bindings, "OPENAI_MODEL").unwrap_or_else(|| "gpt-4o".to_string())
    };

    Some(AiCommitEndpoint {
        base_url,
        api_key,
        model,
        timeout_secs: ai_cfg.timeout_secs.clamp(2, 600),
        use_thinking_model: ai_cfg.use_thinking_model,
    })
}

fn clean_ai_commit_message(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.starts_with("<think>") {
        if let Some(end) = s.find("</think>") {
            s = s[end + "</think>".len()..].trim();
        }
    }
    if s.starts_with("```") {
        let mut lines: Vec<&str> = s.lines().collect();
        if lines
            .first()
            .is_some_and(|l| l.trim_start().starts_with("```"))
        {
            lines.remove(0);
        }
        if lines.last().is_some_and(|l| l.trim() == "```") {
            lines.pop();
        }
        let joined = lines.join("\n");
        let cleaned = joined
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim()
            .to_string();
        return (!cleaned.is_empty()).then_some(cleaned);
    }
    let cleaned = s.trim_matches('"').trim_matches('\'').trim().to_string();
    (!cleaned.is_empty()).then_some(cleaned)
}

pub fn generate_ai_commit_message(
    endpoint: &AiCommitEndpoint,
    staged_diff: &str,
) -> Result<String, String> {
    validate_http_url(&endpoint.base_url)?;
    let url = format!(
        "{}/chat/completions",
        endpoint.base_url.trim_end_matches('/')
    );
    let system_prompt = if endpoint.use_thinking_model {
        "You write concise git commit messages. You may reason briefly inside <think>...</think>, then return only the commit message with a clear 1-line subject (<= 72 chars), conventional commits style when appropriate, no markdown fences, and no surrounding quotes."
    } else {
        "You write concise git commit messages. Return only the commit message with a clear 1-line subject (<= 72 chars), conventional commits style when appropriate, no markdown fences, and no surrounding quotes."
    };
    let mut payload = serde_json::json!({
        "model": endpoint.model,
        "messages": [
            { "role": "system", "content": system_prompt },
            {
                "role": "user",
                "content": format!("Generate a git commit message for these staged changes:\n\n{}", staged_diff)
            }
        ]
    });
    if !endpoint.use_thinking_model {
        payload["temperature"] = serde_json::json!(0.2);
    }
    let body_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let body_file = TempBodyFile::create(&body_bytes)?;

    // Send Authorization header via curl's stdin config so the API key never appears in process args.
    let mut curl_cfg = format!("url = \"{}\"\n", escape_curl_config_value(&url));
    curl_cfg.push_str("header = \"Content-Type: application/json\"\n");
    if let Some(ref key) = endpoint.api_key {
        curl_cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            escape_curl_config_value(key)
        ));
    }

    let mut child = Command::new("curl")
        .args([
            "-sS",
            "-w",
            "\n%{http_code}",
            "--connect-timeout",
            "2",
            "--max-time",
            &endpoint.timeout_secs.to_string(),
            "--proto",
            "=http,https",
            "-X",
            "POST",
            "--data-binary",
            &format!("@{}", body_file.0.display()),
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl unavailable: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_cfg.as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("AI request failed: {}", e))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "AI endpoint unreachable".to_string()
        } else {
            err
        });
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let (resp_body, code_str) = stdout
        .trim_end()
        .rsplit_once('\n')
        .ok_or_else(|| "Invalid AI HTTP response".to_string())?;
    let status_code: u16 = code_str
        .trim()
        .parse()
        .map_err(|_| "Invalid HTTP status from AI endpoint".to_string())?;
    if !(200..300).contains(&status_code) {
        return Err(format!("AI endpoint returned HTTP {}", status_code));
    }

    let parsed: serde_json::Value =
        serde_json::from_str(resp_body).map_err(|e| format!("Invalid AI JSON: {}", e))?;
    let raw_content = parsed["choices"][0]["message"]["content"]
        .as_str()
        .or_else(|| parsed["choices"][0]["text"].as_str())
        .ok_or_else(|| "AI response missing message content".to_string())?;

    clean_ai_commit_message(raw_content)
        .ok_or_else(|| "AI returned empty commit message".to_string())
}

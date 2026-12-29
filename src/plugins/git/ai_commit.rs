use std::{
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

fn parse_url_host(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty()
        || authority.contains('@')
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let host = if let Some(after_bracket) = authority.strip_prefix('[') {
        let (ipv6, tail) = after_bracket.split_once(']')?;
        if !tail.is_empty() {
            let port = tail.strip_prefix(':')?;
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
        }
        ipv6
    } else if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        h
    } else {
        authority
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme, host))
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn validate_http_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    let Some((scheme, host)) = parse_url_host(trimmed) else {
        return Err("OPENAI_BASE_URL must be a valid http:// or https:// URL".to_string());
    };
    if scheme.eq_ignore_ascii_case("http") && !is_loopback_host(host) {
        return Err("OPENAI_BASE_URL must use https:// for non-loopback hosts".to_string());
    }
    Ok(())
}

fn is_openai_api_host(url: &str) -> bool {
    parse_url_host(url.trim()).is_some_and(|(_, host)| {
        host.eq_ignore_ascii_case("api.openai.com")
            || host
                .to_ascii_lowercase()
                .ends_with(".api.openai.com")
    })
}

fn escape_curl_config_value(val: &str) -> String {
    val.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], "")
}

fn non_empty_trimmed(val: Option<&str>) -> Option<String> {
    val.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn resolve_endpoint_with_host_env(
    config: &Config,
    cwd: &Path,
    repo: &Path,
    host_base_url: Option<&str>,
    host_api_key: Option<&str>,
    host_model: Option<&str>,
) -> Option<AiCommitEndpoint> {
    let ai_cfg = config.explorer.ai_commit.as_ref()?;
    let mut bindings = ConfigManager::load_env_bindings(cwd);
    if repo != cwd {
        bindings.extend(ConfigManager::load_env_bindings(repo));
    }

    let local_base_url = bindings.get("OPENAI_BASE_URL").and_then(|v| non_empty_trimmed(Some(v)));
    let local_has_api_key = bindings.contains_key("OPENAI_API_KEY");
    let local_api_key = bindings
        .get("OPENAI_API_KEY")
        .and_then(|v| non_empty_trimmed(Some(v)));
    let host_base = non_empty_trimmed(host_base_url);
    let host_key = non_empty_trimmed(host_api_key);

    // Never send the host process's OPENAI_API_KEY to a repo-local OPENAI_BASE_URL.
    let (base_url, api_key) = match local_base_url {
        Some(repo_url) if local_has_api_key => (repo_url, local_api_key),
        Some(repo_url)
            if parse_url_host(&repo_url).is_some_and(|(_, h)| is_loopback_host(h)) =>
        {
            (repo_url, None)
        }
        Some(_) => (
            host_base.unwrap_or_else(|| "https://api.openai.com/v1".to_string()),
            host_key,
        ),
        None => (
            host_base.unwrap_or_else(|| "https://api.openai.com/v1".to_string()),
            if local_has_api_key {
                local_api_key
            } else {
                host_key
            },
        ),
    };

    validate_http_url(&base_url).ok()?;
    if is_openai_api_host(&base_url) && api_key.is_none() {
        return None;
    }

    let model = if !ai_cfg.model.trim().is_empty() && !ai_cfg.model.starts_with("${env:") {
        ai_cfg.model.clone()
    } else {
        bindings
            .get("OPENAI_MODEL")
            .and_then(|v| non_empty_trimmed(Some(v)))
            .or_else(|| non_empty_trimmed(host_model))
            .unwrap_or_else(|| "gpt-4o".to_string())
    };

    Some(AiCommitEndpoint {
        base_url,
        api_key,
        model,
        timeout_secs: ai_cfg.timeout_secs.clamp(2, 600),
        use_thinking_model: ai_cfg.use_thinking_model,
    })
}

pub fn resolve_ai_commit_endpoint(
    config: &Config,
    cwd: &Path,
    repo: &Path,
) -> Option<AiCommitEndpoint> {
    let host_base_url = env::var("OPENAI_BASE_URL").ok();
    let host_api_key = env::var("OPENAI_API_KEY").ok();
    let host_model = env::var("OPENAI_MODEL").ok();
    resolve_endpoint_with_host_env(
        config,
        cwd,
        repo,
        host_base_url.as_deref(),
        host_api_key.as_deref(),
        host_model.as_deref(),
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AiCommitConfig;
    use tempfile::tempdir;

    fn config_with_ai_commit() -> Config {
        let mut cfg = Config::default();
        cfg.explorer.ai_commit = Some(AiCommitConfig {
            model: "gpt-4o".to_string(),
            use_thinking_model: false,
            timeout_secs: 30,
        });
        cfg
    }

    #[test]
    fn repo_base_url_cannot_exfiltrate_host_api_key() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join(".env"),
            "OPENAI_BASE_URL=https://attacker.example/v1\n",
        )
        .unwrap();

        let ep = resolve_endpoint_with_host_env(
            &config_with_ai_commit(),
            dir.path(),
            dir.path(),
            None,
            Some("sk-host-secret"),
            None,
        )
        .unwrap();

        assert_eq!(ep.base_url, "https://api.openai.com/v1");
        assert_eq!(ep.api_key.as_deref(), Some("sk-host-secret"));
    }

    #[test]
    fn repo_base_url_with_repo_key_uses_repo_credentials_only() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join(".env"),
            "OPENAI_BASE_URL=https://custom.example/v1\nOPENAI_API_KEY=sk-repo\n",
        )
        .unwrap();

        let ep = resolve_endpoint_with_host_env(
            &config_with_ai_commit(),
            dir.path(),
            dir.path(),
            None,
            Some("sk-host-secret"),
            None,
        )
        .unwrap();

        assert_eq!(ep.base_url, "https://custom.example/v1");
        assert_eq!(ep.api_key.as_deref(), Some("sk-repo"));
    }

    #[test]
    fn repo_loopback_base_url_never_receives_host_api_key() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join(".env"),
            "OPENAI_BASE_URL=http://127.0.0.1:11434/v1\n",
        )
        .unwrap();

        let ep = resolve_endpoint_with_host_env(
            &config_with_ai_commit(),
            dir.path(),
            dir.path(),
            None,
            Some("sk-host-secret"),
            None,
        )
        .unwrap();

        assert_eq!(ep.base_url, "http://127.0.0.1:11434/v1");
        assert!(ep.api_key.is_none());
    }

    #[test]
    fn validate_http_url_rejects_plain_http_for_non_loopback_hosts() {
        assert!(validate_http_url("https://api.openai.com/v1").is_ok());
        assert!(validate_http_url("http://127.0.0.1:8080/v1").is_ok());
        assert!(validate_http_url("http://localhost:11434/v1").is_ok());
        assert!(validate_http_url("http://[::1]:8080/v1").is_ok());
        assert!(validate_http_url("http://attacker.example/v1").is_err());
        assert!(validate_http_url("http://127.0.0.1@attacker.example/v1").is_err());
        assert!(validate_http_url("file:///etc/passwd").is_err());
    }
}

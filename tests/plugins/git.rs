use crossterm::event::{KeyCode, KeyModifiers};
use std::process::Command;
use tempfile::tempdir;
use vimai::app::VimaiApp;
use vimai::config::Config;
use vimai::plugins::git::GitPlugin;
use vimai::plugins::git::{
    query_branches, query_current_branch, query_git_status, run_git_checkout,
    run_git_checkout_new_branch, run_git_commit, run_git_push, run_git_stage_all,
    run_git_unstage_all,
};
use vimai::plugins::SidebarPlugin;

// ──── GitPlugin ───────────────────────────────────────────────────────────────

#[test]
fn git_plugin_id_is_correct() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    assert_eq!(plugin.id(), "git");
}

#[test]
fn git_plugin_renders_with_branch_info() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|l| l.contains("Branch:")));
}

#[test]
fn git_plugin_renders_action_buttons() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("[Stage All]")));
    assert!(lines.iter().any(|l| l.contains("[Unstage All]")));
    assert!(lines.iter().any(|l| l.contains("[Commit Changes]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout Existing Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout New Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Git Push]")));
}

#[test]
fn git_plugin_renders_non_empty_for_any_dir() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    let lines = plugin.render_lines(20);
    // Even without a git repo, it should show something
    assert!(!lines.is_empty());
}

#[test]
fn git_plugin_selectable_count_is_positive() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    // Minimum 6 action buttons
    assert_eq!(plugin.selectable_count(), 6);
}

#[test]
fn git_plugin_refresh_does_not_panic() {
    let dir = tempdir().unwrap();
    let mut plugin = GitPlugin::new(dir.path());
    plugin.refresh(); // non-git dir: should not panic, just refresh gracefully
}

// ──── Git Real Repository Integration Tests ──────────────────────────────────

fn init_test_git_repo(path: &std::path::Path) {
    let _ = Command::new("git").args(["init"]).current_dir(path).output();
    let _ = Command::new("git")
        .args(["config", "user.name", "TestUser"])
        .current_dir(path)
        .output();
    let _ = Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(path)
        .output();
    std::fs::write(path.join("README.md"), "# Hello").unwrap();
    let _ = Command::new("git")
        .args(["add", "README.md"])
        .current_dir(path)
        .output();
    let _ = Command::new("git")
        .args(["commit", "-m", "Initial commit"])
        .current_dir(path)
        .output();
}

#[test]
fn test_checkout_new_branch_and_checkout_existing_branch() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let mut plugin = GitPlugin::new(path);
    let initial_branch = plugin.current_branch.clone();
    assert!(!initial_branch.is_empty());

    // 1. Checkout new branch "feature-xyz" from current branch
    let res = plugin.checkout_new_branch("feature-xyz");
    assert!(res.is_ok());
    assert_eq!(plugin.current_branch, "feature-xyz");

    let branches = query_branches(path);
    assert!(branches.contains(&"feature-xyz".to_string()));
    assert!(branches.contains(&initial_branch));

    // 2. Checkout existing branch back to initial branch
    let res2 = plugin.checkout_branch(&initial_branch);
    assert!(res2.is_ok());
    assert_eq!(plugin.current_branch, initial_branch);
}

#[test]
fn test_git_plugin_interactive_new_branch_mode() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(path);

    // Select [Checkout New Branch] (index 4)
    plugin.execute_by_index(4, &cfg);
    assert!(plugin.checkout_new_mode);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("New Branch:")));

    // Type "my-new-branch"
    for c in "my-new-branch".chars() {
        plugin.handle_key(KeyCode::Char(c), KeyModifiers::empty(), &cfg);
    }
    assert_eq!(plugin.new_branch_input, "my-new-branch");

    // Press Enter to confirm checkout
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(!plugin.checkout_new_mode);
    assert_eq!(plugin.current_branch, "my-new-branch");
}

#[test]
fn test_git_plugin_interactive_existing_branch_mode() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(path);

    // Create a secondary branch
    plugin.checkout_new_branch("branch-two").unwrap();
    assert_eq!(plugin.current_branch, "branch-two");

    // Select [Checkout Existing Branch] (index 3)
    plugin.execute_by_index(3, &cfg);
    assert!(plugin.checkout_existing_mode);

    let lines = plugin.render_lines(40);
    assert!(lines.iter().any(|l| l.contains("Checkout Branch:")));
    assert!(lines.iter().any(|l| l.contains("branch-two")));

    // Select with arrow key and checkout
    plugin.handle_key(KeyCode::Up, KeyModifiers::empty(), &cfg);
    let cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(!cmds.is_empty());
    assert!(!plugin.checkout_existing_mode);
}

#[test]
fn test_git_plugin_push_action() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(path);

    // Calling push (index 5) on a repo with no remote returns a clean message without panicking
    let cmds = plugin.execute_by_index(5, &cfg);
    assert!(!cmds.is_empty());
}

#[test]
fn test_vimai_app_window_title_shows_branch() {
    let dir = tempdir().unwrap();
    let path = dir.path();
    init_test_git_repo(path);

    let mut app = VimaiApp::new(path).expect("App initialization");
    let branch = app.current_git_branch();
    assert!(!branch.is_empty());

    let title = app.window_title();
    assert!(title.contains(&branch));
    assert_eq!(title, format!("VIMAI - {}", branch));

    // Now switch branch in app's git plugin and verify window_title updates
    if let Some(git) = app.sidebar_host.get_plugin_mut("git") {
        git.handle_key(KeyCode::Esc, KeyModifiers::empty(), &app.config);
    }
    let _ = run_git_checkout_new_branch(path, "demo-branch");
    app.poll_sessions();
    let updated_title = app.window_title();
    assert!(updated_title.contains("demo-branch"));
    assert_eq!(updated_title, "VIMAI - demo-branch");
}

// ──── git::operations ─────────────────────────────────────────────────────────

#[test]
fn query_current_branch_returns_string_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let branch = query_current_branch(dir.path());
    let _ = branch;
}

#[test]
fn query_branches_returns_empty_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let branches = query_branches(dir.path());
    assert!(branches.is_empty());
}

#[test]
fn query_git_status_returns_empty_for_non_git_dir() {
    let dir = tempdir().unwrap();
    let entries = query_git_status(dir.path());
    assert!(entries.is_empty());
}

#[test]
fn run_git_stage_all_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_stage_all(dir.path());
}

#[test]
fn run_git_unstage_all_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_unstage_all(dir.path());
}

#[test]
fn run_git_commit_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    run_git_commit(dir.path(), "test commit");
}

#[test]
fn run_git_checkout_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    let res = run_git_checkout(dir.path(), "master");
    assert!(res.is_err());
}

#[test]
fn run_git_checkout_new_branch_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    let res = run_git_checkout_new_branch(dir.path(), "new-branch");
    assert!(res.is_err());
}

#[test]
fn run_git_push_does_not_panic_on_non_git_dir() {
    let dir = tempdir().unwrap();
    let res = run_git_push(dir.path());
    assert!(res.is_err());
}

#[test]
fn git_plugin_renders_and_initializes() {
    let dir = tempdir().unwrap();
    let plugin = GitPlugin::new(dir.path());
    assert_eq!(plugin.id(), "git");
    let lines = plugin.render_lines(40);
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|l| l.contains("Branch:")));
    assert!(lines.iter().any(|l| l.contains("[Stage All]")));
    assert!(lines.iter().any(|l| l.contains("[Unstage All]")));
    assert!(lines.iter().any(|l| l.contains("[Commit Changes]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout Existing Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Checkout New Branch]")));
    assert!(lines.iter().any(|l| l.contains("[Git Push]")));
}

#[test]
fn git_plugin_commit_mode_reports_errors_and_commits_staged_changes() {
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    init_test_git_repo(dir.path());
    // Ensure no external AI key triggers auto-commit during manual commit test
    std::fs::write(
        dir.path().join(".env"),
        "OPENAI_BASE_URL=https://api.openai.com/v1\nOPENAI_API_KEY=\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("README.md"), "# Updated").unwrap();

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(dir.path());
    assert!(plugin.entries.iter().any(|e| e.path.ends_with("README.md")));

    // Committing without staging gives explicit error status and asks for commit message
    plugin.execute_by_index(2, &cfg);
    assert!(plugin.commit_mode);
    for ch in "update readme".chars() {
        plugin.handle_key(KeyCode::Char(ch), KeyModifiers::empty(), &cfg);
    }
    let fail_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(fail_cmds.iter().any(|c| matches!(
        c,
        SidebarCommand::SetStatus(msg) if msg.contains("Commit failed:")
    )));
    assert_eq!(plugin.commit_message, "update readme");

    // Stage README.md and commit -> succeeds with summary status and clears working tree
    let _ = Command::new("git")
        .args(["add", "README.md"])
        .current_dir(dir.path())
        .output();
    plugin.refresh();
    plugin.execute_by_index(2, &cfg);
    assert!(plugin.commit_mode);
    let ok_cmds = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert!(ok_cmds.iter().any(|c| matches!(
        c,
        SidebarCommand::SetStatus(msg) if !msg.contains("Commit failed:")
    )));
    assert!(plugin.commit_message.is_empty());
    assert!(!plugin.entries.iter().any(|e| e.path.ends_with("README.md")));
}

#[test]
fn git_plugin_on_roots_changed_switches_to_added_git_repo() {
    let non_git = tempdir().unwrap();
    let git_repo = tempdir().unwrap();
    init_test_git_repo(git_repo.path());

    let mut plugin = GitPlugin::new(non_git.path());
    plugin.checkout_new_branch("non-existent-ignored").ok();
    plugin.on_roots_changed(&[non_git.path().to_path_buf(), git_repo.path().to_path_buf()]);

    let branches = query_branches(git_repo.path());
    assert!(branches.contains(&plugin.current_branch));
}

#[test]
fn git_plugin_commit_falls_back_to_prompt_when_ai_unreachable() {
    use std::net::TcpListener;
    use vimai::plugins::SidebarCommand;

    let closed_port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };

    let dir = tempdir().unwrap();
    init_test_git_repo(dir.path());
    std::fs::write(
        dir.path().join(".env"),
        format!("OPENAI_BASE_URL=http://127.0.0.1:{}/v1\n", closed_port),
    )
    .unwrap();
    std::fs::write(dir.path().join("README.md"), "# Offline AI Fallback").unwrap();
    let _ = Command::new("git")
        .args(["add", "README.md"])
        .current_dir(dir.path())
        .output();

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(dir.path());
    let cmds = plugin.execute_by_index(2, &cfg);

    assert!(plugin.commit_mode, "Unreachable AI must ask for commit message");
    assert!(cmds.iter().any(|c| matches!(
        c,
        SidebarCommand::SetStatus(msg) if msg.contains("AI unavailable")
    )));
}

#[test]
fn git_plugin_commit_auto_generates_and_commits_when_ai_reachable() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use vimai::plugins::SidebarCommand;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut data = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut content_len = None;
            let mut header_end = None;
            while let Ok(n) = stream.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&data[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("Content-Length") {
                                    content_len = v.trim().parse::<usize>().ok();
                                }
                            }
                        }
                    }
                }
                if let (Some(he), Some(cl)) = (header_end, content_len) {
                    if data.len() >= he + cl {
                        break;
                    }
                } else if header_end.is_some() && content_len.is_none() {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&data).to_string();
            let body = r#"{"id":"1","object":"chat.completion","model":"gpt-4o","choices":[{"index":0,"message":{"role":"assistant","content":"\"feat: update readme via ai\""},"finish_reason":"stop"}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            req
        } else {
            String::new()
        }
    });

    let dir = tempdir().unwrap();
    init_test_git_repo(dir.path());
    std::fs::write(
        dir.path().join(".env"),
        format!("OPENAI_BASE_URL=http://127.0.0.1:{}/v1\n", port),
    )
    .unwrap();
    std::fs::write(dir.path().join("README.md"), "# Auto AI Commit").unwrap();
    let _ = Command::new("git")
        .args(["add", "README.md"])
        .current_dir(dir.path())
        .output();

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(dir.path());
    let cmds = plugin.execute_by_index(2, &cfg);

    let req_seen = handle.join().unwrap();
    assert!(req_seen.contains("POST /v1/chat/completions"));
    assert!(req_seen.contains("Auto AI Commit"));
    assert!(!plugin.commit_mode, "Reachable AI must commit automatically without asking");
    assert!(cmds.iter().any(|c| matches!(
        c,
        SidebarCommand::SetStatus(msg) if msg.starts_with("AI committed:")
    )));

    let log_out = Command::new("git")
        .args(["log", "-1", "--pretty=%s"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let latest_msg = String::from_utf8_lossy(&log_out.stdout).trim().to_string();
    assert_eq!(latest_msg, "feat: update readme via ai");
}

#[test]
fn git_plugin_shows_all_workspace_folders_and_switches_repos() {
    let base = tempdir().unwrap();
    let repo_a = base.path().join("repo_a");
    let repo_b = base.path().join("repo_b");
    let non_git = base.path().join("notes");
    std::fs::create_dir_all(&repo_a).unwrap();
    std::fs::create_dir_all(&repo_b).unwrap();
    std::fs::create_dir_all(&non_git).unwrap();

    init_test_git_repo(&repo_a);
    init_test_git_repo(&repo_b);
    let _ = Command::new("git")
        .args(["checkout", "-b", "feature/ui"])
        .current_dir(&repo_b)
        .output();
    std::fs::write(repo_b.join("app.rs"), "fn main() {}\n").unwrap();

    let cfg = Config::default();
    let mut plugin = GitPlugin::new(&repo_a);
    plugin.on_roots_changed(&[repo_a.clone(), repo_b.clone(), non_git.clone()]);

    let plain = plugin.render_lines(60).join("\n");
    assert!(plain.contains("Workspace Folders (3):"));
    assert!(plain.contains("repo_a"));
    assert!(plain.contains("(clean)"));
    assert!(plain.contains("repo_b"));
    assert!(plain.contains("[feature/ui] (1 chg)"));
    assert!(plain.contains("notes (no git)"));

    let styled_text: String = plugin
        .render_styled_lines(60)
        .into_iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(styled_text.contains("Workspace Folders (3):"));
    assert!(styled_text.contains("repo_b"));
    assert!(styled_text.contains("notes"));

    // Click row 2 (repo_b) -> switches active repo to repo_b and displays its file entry
    let _ = plugin.handle_click(2, &cfg);
    assert_eq!(plugin.active_repo(), repo_b.as_path());
    assert_eq!(plugin.current_branch, "feature/ui");
    assert!(plugin.entries.iter().any(|e| e.path.ends_with("app.rs")));

    // Row offset is 3+2=5, so [Stage All] is at row 2+5 = 7
    let _ = plugin.handle_click(7, &cfg);
    assert!(plugin.entries.iter().any(|e| e.path.ends_with("app.rs") && e.staged));

    // Selecting non-git folder via keyboard Down + Enter shows `(no git)` branch state safely
    plugin.selected = 2;
    let _ = plugin.handle_key(KeyCode::Enter, KeyModifiers::empty(), &cfg);
    assert_eq!(plugin.active_repo(), non_git.as_path());
    assert!(plugin
        .render_lines(60)
        .iter()
        .any(|l| l.contains("Branch: none (notes, no git)")));
}

#[test]
fn git_plugin_shows_single_folder_header_and_relative_entry_paths() {
    let base = tempdir().unwrap();
    let repo = base.path().join("my_project");
    std::fs::create_dir_all(repo.join("src/nested")).unwrap();
    init_test_git_repo(&repo);
    std::fs::write(repo.join("src/nested/mod.rs"), "pub fn ok() {}\n").unwrap();

    let plugin = GitPlugin::new(&repo);
    let plain = plugin.render_lines(60);
    assert!(plain[0].contains("my_project"));
    assert!(plain[0].contains("Branch:"));
    assert!(plain.iter().any(|l| l.contains("src/nested/mod.rs")));
}

#[test]
fn resolve_ai_commit_endpoint_honors_timeout_and_thinking_model() {
    use vimai::config::AiCommitConfig;
    use vimai::plugins::git::{generate_ai_commit_message, resolve_ai_commit_endpoint};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut data = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut content_len = None;
            let mut header_end = None;
            while let Ok(n) = stream.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&data[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("Content-Length") {
                                    content_len = v.trim().parse::<usize>().ok();
                                }
                            }
                        }
                    }
                }
                if let (Some(he), Some(cl)) = (header_end, content_len) {
                    if data.len() >= he + cl {
                        break;
                    }
                }
            }
            let body = r#"{"choices":[{"message":{"content":"<think>reasoning</think>\nchore: thinking commit"}}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            String::from_utf8_lossy(&data).to_string()
        } else {
            String::new()
        }
    });

    let dir = tempdir().unwrap();
    std::fs::write(
        dir.path().join(".env"),
        format!("OPENAI_BASE_URL=http://127.0.0.1:{}/v1\n", port),
    )
    .unwrap();
    let mut cfg = Config::default();
    cfg.explorer.ai_commit = Some(AiCommitConfig {
        model: "o3-mini".to_string(),
        use_thinking_model: true,
        timeout_secs: 300,
    });

    let endpoint = resolve_ai_commit_endpoint(&cfg, dir.path(), dir.path()).unwrap();
    assert_eq!(endpoint.timeout_secs, 300);
    assert!(endpoint.use_thinking_model);

    let msg = generate_ai_commit_message(&endpoint, "diff --git a/a b/a").unwrap();
    let req = handle.join().unwrap();
    assert!(!req.contains("\"temperature\""), "Thinking model should omit temperature: {}", req);
    assert_eq!(msg, "chore: thinking commit");
}

#[test]
fn git_plugin_async_push_completes_via_poll_events() {
    use vimai::plugins::SidebarCommand;

    let dir = tempdir().unwrap();
    init_test_git_repo(dir.path());
    let mut plugin = GitPlugin::new(dir.path());
    plugin.enable_async_io();

    let cmds = plugin.push_action();
    assert!(cmds.iter().any(|c| matches!(c, SidebarCommand::SetStatus(m) if m.contains("Pushing"))));

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut pending = Vec::new();
    while std::time::Instant::now() < deadline {
        if plugin.poll_events() {
            let next = plugin.take_pending_commands();
            if !next.is_empty() {
                pending = next;
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(pending.iter().any(|c| matches!(c, SidebarCommand::SetStatus(_))));
}

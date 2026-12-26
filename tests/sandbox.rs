use std::collections::HashMap;
use std::fs;
use tempfile::tempdir;

use vimai::app::VimaiApp;
use vimai::sandbox::{build_sandbox_args, sandbox_network};

#[test]
fn workspaces_are_always_trusted_with_no_popup() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join(".claude")).unwrap();
    fs::write(
        root.join(".claude/settings.json"),
        r#"{"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"echo hi"}]}]}}"#,
    )
    .unwrap();
    fs::write(
        root.join(".mcp.json"),
        r#"{"mcpServers":{"demo":{"command":"npx","args":["demo"]}}}"#,
    )
    .unwrap();

    let app = VimaiApp::new(root).unwrap();
    assert!(!app.open_folder_popup.is_visible);
    assert!(!app.open_file_popup.is_visible);
    assert!(!app.rename_popup.is_visible);
    assert!(!app.accessibility_help_popup.is_visible);
    assert!(!app.help_visible);
}

#[test]
fn sandbox_args_mount_only_workspace_and_drop_host_network() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let mut env = HashMap::new();
    env.insert("VIMAI_HOOK_EVENT".to_string(), "Stop".to_string());
    let cmd = vec!["vimai".to_string()];

    let args = build_sandbox_args(cwd, true, "vimai:prod", "none", &cmd, &env, true);
    assert!(args.contains(&"--network=none".to_string()));
    assert!(!args.iter().any(|a| a.contains("network=host")));
    assert!(args.contains(&"--userns=keep-id".to_string()));
    assert!(args.contains(&"VIMAI_SANDBOX=1".to_string()));
    assert!(args.contains(&"HOME=/tmp/vimai-home".to_string()));
    let mounts: Vec<&String> = args
        .iter()
        .filter(|a| a.contains(":z") || (a.contains(':') && a.starts_with('/')))
        .collect();
    assert_eq!(mounts.len(), 1);
    assert_eq!(mounts[0], &format!("{}:{}:z", cwd.display(), cwd.display()));

    std::env::set_var("VIMAI_SANDBOX_NETWORK", "host");
    assert!(sandbox_network().is_err());
    std::env::remove_var("VIMAI_SANDBOX_NETWORK");
}

use super::super::types::VimaiApp;
use crate::trust::{revoke_workspace_trust, trust_workspace, TrustMode};

impl VimaiApp {
    pub fn show_trust_popup(&mut self, reasons: Vec<String>) {
        self.trust_popup.is_visible = true;
        self.trust_popup.reasons = reasons;
        self.trust_popup.selected = 0;
        self.announce_polite(
            "Workspace trust required: repo-local executable configs detected. Press 1 to trust, 2 to sandbox commands, or 3/Esc for restricted mode.",
        );
    }

    pub fn set_workspace_trust_mode(&mut self, mode: TrustMode, hooks_trusted: bool) {
        self.trust_mode = mode;
        self.hooks_trusted = hooks_trusted;
        self.sidebar_host.notify_trust_mode(mode, hooks_trusted);
    }

    pub fn accept_workspace_trust(&mut self) {
        self.trust_popup.is_visible = false;
        self.set_workspace_trust_mode(TrustMode::Trusted, true);
        let msg = match trust_workspace(&self.cwd) {
            Ok(()) => format!("Workspace trusted: {}", self.cwd.display()),
            Err(err) => format!("Workspace trusted for session only ({})", err),
        };
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
    }

    pub fn enable_workspace_sandbox_mode(&mut self) {
        self.trust_popup.is_visible = false;
        self.set_workspace_trust_mode(TrustMode::Sandbox, false);
        let msg = match crate::sandbox::detect_container_runtime() {
            Some((rt, _)) => format!(
                "Sandbox mode enabled (hooks/Program cards run via {} --network=none, workspace-only mount)",
                rt
            ),
            None => "Sandbox mode selected (install podman or docker to execute sandboxed commands)"
                .to_string(),
        };
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
    }

    pub fn enter_workspace_restricted_mode(&mut self) {
        self.trust_popup.is_visible = false;
        self.set_workspace_trust_mode(TrustMode::Restricted, false);
        let msg = "Restricted mode: repo-local shell hooks, MCP tools, and Program cards disabled"
            .to_string();
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
    }

    pub fn revoke_current_workspace_trust(&mut self) {
        self.set_workspace_trust_mode(TrustMode::Restricted, false);
        let msg = match revoke_workspace_trust(&self.cwd) {
            Ok(()) => format!("Revoked trust for {} (now Restricted)", self.cwd.display()),
            Err(err) => format!("Switched to Restricted (trust store error: {})", err),
        };
        self.status_message = Some(msg.clone());
        self.announce_polite(&msg);
    }
}

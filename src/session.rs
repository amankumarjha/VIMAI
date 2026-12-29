use anyhow::{Context, Result};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::{
    io::{Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const CHILD_REAP_TIMEOUT: Duration = Duration::from_millis(500);

fn reap_child_bounded(child: &mut (dyn portable_pty::Child + Send + Sync)) {
    let deadline = Instant::now() + CHILD_REAP_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if Instant::now() >= deadline => return,
            Ok(None) => thread::sleep(Duration::from_millis(5)),
        }
    }
}

pub const DEFAULT_ROWS: u16 = 24;
pub const DEFAULT_COLS: u16 = 80;

pub struct PaneOutput {
    pub pane_id: u32,
    pub bytes: Vec<u8>,
}

pub struct PaneSession {
    pub pane_id: u32,
    pub master: Box<dyn MasterPty + Send>,
    pub writer: Box<dyn Write + Send>,
    pub child: Box<dyn portable_pty::Child + Send + Sync>,
    pub terminal: vt100::Parser,
    pub launch_command: String,
    pub last_command: String,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub current_rows: u16,
    pub current_cols: u16,
    pub is_alive: Arc<AtomicBool>,
}

fn build_pty_command(
    program: &str,
    args: &[String],
    cwd: &Path,
    envs: &[(String, String)],
) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(program);
    cmd.cwd(cwd);
    if !args.is_empty() {
        cmd.args(args);
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    if !envs.iter().any(|(k, _)| k == "TERM") {
        let term = std::env::var("TERM").unwrap_or_else(|_| "xterm-256color".to_string());
        cmd.env("TERM", term);
    }
    if !envs.iter().any(|(k, _)| k == "COLORTERM") {
        let colorterm = std::env::var("COLORTERM").unwrap_or_else(|_| "truecolor".to_string());
        cmd.env("COLORTERM", colorterm);
    }
    cmd
}

impl PaneSession {
    pub fn new(
        pane_id: u32,
        command_line: &str,
        cwd: &Path,
        envs: &[(String, String)],
        output_tx: Sender<PaneOutput>,
    ) -> Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: DEFAULT_ROWS,
                cols: DEFAULT_COLS,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("failed to open pty")?;

        let parts = shell_words::split(command_line).unwrap_or_else(|_| vec!["bash".to_string()]);
        let program = parts.first().cloned().unwrap_or_else(|| "bash".to_string());
        let args = if parts.len() > 1 {
            parts[1..].to_vec()
        } else {
            Vec::new()
        };

        let cmd = build_pty_command(&program, &args, cwd, envs);
        let mut spawn_res = pair.slave.spawn_command(cmd);
        if spawn_res.is_err() && program != "bash" && program != "sh" {
            let fallback_cmd = build_pty_command("bash", &[], cwd, envs);
            if let Ok(c) = pair.slave.spawn_command(fallback_cmd) {
                spawn_res = Ok(c);
            } else {
                let sh_cmd = build_pty_command("sh", &[], cwd, &[]);
                spawn_res = pair.slave.spawn_command(sh_cmd);
            }
        }

        let child = spawn_res.context("failed to spawn child command")?;
        let master = pair.master;
        let mut reader = master
            .try_clone_reader()
            .context("failed to clone pty reader")?;
        let writer = master.take_writer().context("failed to take pty writer")?;

        let is_alive = Arc::new(AtomicBool::new(true));
        let is_alive_reader = Arc::clone(&is_alive);
        let tx = output_tx;
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if tx
                    .send(PaneOutput {
                        pane_id,
                        bytes: buf[..n].to_vec(),
                    })
                    .is_err()
                {
                    break;
                }
            }
            is_alive_reader.store(false, Ordering::SeqCst);
        });

        Ok(Self {
            pane_id,
            master,
            writer,
            child,
            terminal: vt100::Parser::new(DEFAULT_ROWS, DEFAULT_COLS, 0),
            launch_command: command_line.to_string(),
            last_command: command_line.to_string(),
            cursor_x: 0,
            cursor_y: 0,
            current_rows: DEFAULT_ROWS,
            current_cols: DEFAULT_COLS,
            is_alive,
        })
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()?;
        Ok(())
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<()> {
        let rows = rows.max(1);
        let cols = cols.max(1);
        if rows == self.current_rows && cols == self.current_cols {
            return Ok(());
        }
        self.current_rows = rows;
        self.current_cols = cols;
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
        self.terminal.set_size(rows, cols);
        Ok(())
    }

    pub fn process_output(&mut self, bytes: &[u8]) {
        self.terminal.process(bytes);
        let (row, col) = self.terminal.screen().cursor_position();
        self.cursor_x = col as usize;
        self.cursor_y = row as usize;
    }

    pub fn is_alive(&mut self) -> bool {
        if !self.is_alive.load(Ordering::SeqCst) {
            return false;
        }
        #[cfg(target_os = "linux")]
        if let Some(pid) = self.child.process_id() {
            if !std::path::Path::new(&format!("/proc/{}", pid)).exists() {
                self.is_alive.store(false, Ordering::SeqCst);
                return false;
            }
        }
        match self.child.try_wait() {
            Ok(Some(_)) | Err(_) => {
                self.is_alive.store(false, Ordering::SeqCst);
                false
            }
            Ok(None) => true,
        }
    }

    pub fn is_alive_ref(&self) -> bool {
        if !self.is_alive.load(Ordering::SeqCst) {
            return false;
        }
        #[cfg(target_os = "linux")]
        if let Some(pid) = self.child.process_id() {
            if !std::path::Path::new(&format!("/proc/{}", pid)).exists() {
                self.is_alive.store(false, Ordering::SeqCst);
                return false;
            }
        }
        true
    }

    pub fn kill(&mut self) -> Result<()> {
        self.is_alive.store(false, Ordering::SeqCst);
        let _ = self.child.kill();
        reap_child_bounded(&mut *self.child);
        Ok(())
    }
}

impl Drop for PaneSession {
    fn drop(&mut self) {
        self.is_alive.store(false, Ordering::SeqCst);
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            reap_child_bounded(&mut *self.child);
        }
    }
}

pub struct SessionManager {
    pub output_tx: Sender<PaneOutput>,
    pub output_rx: Receiver<PaneOutput>,
}

impl SessionManager {
    pub fn new() -> Self {
        let (output_tx, output_rx) = channel();
        Self {
            output_tx,
            output_rx,
        }
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

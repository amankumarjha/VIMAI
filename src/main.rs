use anyhow::Result;
use crossterm::{
    cursor::{Hide, SetCursorStyle, Show},
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen, SetTitle,
    },
};
use ratatui::{backend::CrosstermBackend, layout::Rect, Terminal};
use std::{
    env,
    io::{self, stdout, Write},
    path::Path,
    time::Duration,
};

use vimai::app::VimaiApp;
use vimai::pid::{kill_existing_vimai_instances, remove_pid_file};

fn main() -> Result<()> {
    let cwd = env::current_dir()?;
    let args: Vec<String> = env::args().collect();

    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("VIMAI v1.0.0 (Rust)");
        return Ok(());
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "VIMAI v1.0.0 - AI-Enhanced Terminal Multiplexer & Editor\n\n\
             FLAGS:\n  \
             --accessible, --a11y           Enable accessibility roles & live status region\n  \
             --high-contrast, --hc          Enable WCAG AAA (>= 7:1) high-contrast palette\n  \
             --screen-reader, --sr          Enable screen-reader plain headers & landmarks\n  \
             --reduced-motion, --rm         Pause animated flow pulses\n  \
             --flowgraph                    Generate flowgraph/graph.json and index.html\n  \
             --sandbox                      Run full VIMAI inside isolated container (workspace only, no $HOME, --network=none)\n  \
             --sandbox-exec                 Native editor; run repo-local hooks & Program cards in container sandbox\n  \
             --restricted                   Native editor; block repo-local shell hooks, MCP tools & Program cards\n  \
             --trust                        Trust current workspace for this session (without persisting)\n  \
             --help-accessibility, --a11y-help  Print full accessibility & WCAG guide\n  \
             -v, --version                  Print version\n  \
             -h, --help                     Print this help"
        );
        return Ok(());
    }

    if args.iter().any(|a| a == "--flowgraph") {
        let graph = vimai::flowgraph::generate_flow_graph(&cwd)
            .map_err(anyhow::Error::msg)?;
        println!(
            "Generated flowgraph/graph.json and flowgraph/index.html ({} files, {} links, {} entry, {} exit)",
            graph.nodes.len(),
            graph.edges.len(),
            graph.entrypoints.len(),
            graph.exitpoints.len()
        );
        return Ok(());
    }

    if args.iter().any(|a| a == "--sandbox") && !vimai::trust::is_in_sandbox() {
        let passthrough: Vec<String> = args
            .iter()
            .skip(1)
            .filter(|a| *a != "--sandbox")
            .cloned()
            .collect();
        if let Err(err) = vimai::sandbox::launch_sandboxed_app(&cwd, &passthrough) {
            eprintln!("VIMAI sandbox error: {}", err);
            std::process::exit(1);
        }
        return Ok(());
    }

    if args
        .iter()
        .any(|a| a == "--help-accessibility" || a == "--a11y-help")
    {
        let app = VimaiApp::new(&cwd)?;
        for line in app.build_accessibility_help_lines() {
            println!("{}", line);
        }
        return Ok(());
    }

    kill_existing_vimai_instances(&cwd);
    configure_scoped_git_env(&cwd);

    let initial_branch = vimai::plugins::git::query_current_branch(&cwd);
    let initial_title = if initial_branch.is_empty() {
        "VIMAI".to_string()
    } else {
        format!("VIMAI - {}", initial_branch)
    };

    enable_raw_mode()?;
    let mut out = stdout();
    execute!(
        out,
        EnterAlternateScreen,
        EnableMouseCapture,
        Hide,
        SetTitle(&initial_title)
    )?;
    let backend = CrosstermBackend::new(out);
    let mut terminal = Terminal::new(backend)?;

    let app_res = run_app(&mut terminal, &cwd, &args);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        SetCursorStyle::DefaultUserShape,
        Show
    )?;
    terminal.show_cursor()?;

    remove_pid_file(&cwd);
    let preview_dir = std::env::temp_dir()
        .join("vimai_preview")
        .join(format!("pid_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(preview_dir);

    if let Err(err) = app_res {
        eprintln!("VIMAI terminated with error: {:?}", err);
    }

    Ok(())
}

/// Applies workspace-scoped Git settings via `GIT_CONFIG_*` env vars so `~/.gitconfig` is never mutated.
fn configure_scoped_git_env(cwd: &Path) {
    let existing = env::var("GIT_CONFIG_COUNT")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let entries = [
        ("safe.directory".to_string(), cwd.to_string_lossy().to_string()),
        ("diff.tool".to_string(), "vimdiff".to_string()),
    ];
    for (idx, (k, v)) in entries.into_iter().enumerate() {
        let slot = existing + idx;
        env::set_var(format!("GIT_CONFIG_KEY_{}", slot), k);
        env::set_var(format!("GIT_CONFIG_VALUE_{}", slot), v);
    }
    env::set_var("GIT_CONFIG_COUNT", (existing + 2).to_string());
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    cwd: &Path,
    args: &[String],
) -> Result<()> {
    let mut app = VimaiApp::new(cwd)?;
    if args.iter().any(|a| a == "--accessible" || a == "--a11y") {
        app.config.accessibility.enabled = true;
    }
    if args.iter().any(|a| a == "--high-contrast" || a == "--hc") {
        app.config.accessibility.high_contrast = true;
    }
    if args.iter().any(|a| a == "--screen-reader" || a == "--sr") {
        app.config.accessibility.screen_reader_mode = true;
    }
    if args.iter().any(|a| a == "--reduced-motion" || a == "--rm") {
        app.config.accessibility.reduced_motion = true;
    }
    if args.iter().any(|a| a == "--sandbox-exec") {
        app.enable_workspace_sandbox_mode();
    } else if args.iter().any(|a| a == "--restricted") {
        app.enter_workspace_restricted_mode();
    } else if args.iter().any(|a| a == "--trust") {
        app.trust_popup.is_visible = false;
        app.set_workspace_trust_mode(vimai::trust::TrustMode::Trusted, true);
        app.status_message = Some("Workspace trusted for this session".to_string());
    }

    let mut needs_redraw = true;
    let mut last_cursor_style = None;
    let mut last_title = app.window_title();
    let mut out = io::stdout();
    let _ = execute!(out, SetTitle(&last_title));

    loop {
        if app.poll_sessions() {
            needs_redraw = true;
        }

        let current_title = app.window_title();
        if current_title != last_title {
            let mut out = io::stdout();
            let _ = execute!(out, SetTitle(&current_title));
            last_title = current_title;
        }

        if needs_redraw {
            terminal.draw(|f| app.render(f))?;
            if let Some(style) = app.desired_cursor_style() {
                if last_cursor_style != Some(style) {
                    let mut out = io::stdout();
                    let _ = execute!(out, style);
                    last_cursor_style = Some(style);
                }
            }
            let alerts = app.drain_terminal_alerts();
            if !alerts.is_empty() {
                let mut out = io::stdout();
                for seq in alerts {
                    let _ = out.write_all(seq.as_bytes());
                }
                let _ = out.flush();
            }
            needs_redraw = false;
        }

        if app.should_quit {
            break;
        }

        if event::poll(Duration::from_millis(20))? {
            needs_redraw = true;
            match event::read()? {
                Event::Key(key) => app.handle_key_event(key.code, key.modifiers),
                Event::Mouse(mouse) => {
                    let size = terminal.size()?;
                    app.handle_mouse_event(mouse, Rect::new(0, 0, size.width, size.height));
                }
                Event::Resize(cols, rows) => {
                    let _ = terminal.resize(Rect::new(0, 0, cols, rows));
                }
                _ => {}
            }
        }
    }

    Ok(())
}

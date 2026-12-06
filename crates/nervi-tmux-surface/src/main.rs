//! Composition root for the Nervi tmux sidebar surface.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use nervi_tmux_surface::app;
use nervi_tmux_surface::cli;
use nervi_tmux_surface::tmux;

const USAGE: &str = "\
nervi-tmux-surface - the tmux sidebar surface of the Nervi hub

Usage:
  nervi-tmux-surface            Run the sidebar TUI (inside a tmux split pane).
  nervi-tmux-surface install    Wire keys, options and hooks into this tmux.
  nervi-tmux-surface toggle     Open or toggle focus on the sidebar in one window.
  nervi-tmux-surface close      Close the sidebar when its pane is focused.
  nervi-tmux-surface auto-close Close a window that only has the sidebar left.

The sidebar reads jobs from nervi-hub on 127.0.0.1:17890.
  j/k        preview selected job in the sibling pane
  Enter      jump to that job's pane (another machine: its ssh pane, and that
             machine's tmux selects the job's own window)
  h/l/Tab    cycle the status filter
  S-Tab      Prompt / Git panel; C-d/C-u scroll, Space folds it
  prefix+e   open (no focus) / toggle focus
  prefix+q   close when sidebar focused (q/Esc unfocus)";

const EXIT_OK: u8 = 0;
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    nervi_surface_core::log::init("nervi-tmux", env!("CARGO_CRATE_NAME"));
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(code) = cli::run(&args) {
        return ExitCode::from(code.clamp(0, 255) as u8);
    }
    if args.is_empty() {
        return run_tui();
    }
    eprintln!("{USAGE}");
    ExitCode::from(EXIT_USAGE)
}

fn run_tui() -> ExitCode {
    if env::var_os("TMUX_PANE").is_none() {
        eprintln!("TMUX_PANE not set");
        return ExitCode::from(EXIT_USAGE);
    }
    let bottom_height = bottom_height_from_tmux();
    #[cfg(feature = "snapshot")]
    if nervi_tmux_surface::snapshot::requested() {
        return exit_code(nervi_tmux_surface::snapshot::run(bottom_height));
    }
    exit_code(app::run(bottom_height, home()))
}

fn exit_code(result: std::io::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::from(EXIT_OK),
        Err(err) => {
            eprintln!("nervi-tmux-surface: {err}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}

fn bottom_height_from_tmux() -> u16 {
    let raw = tmux::display_message(
        "#{pane_id}",
        &format!("#{{{}}}", tmux::SIDEBAR_BOTTOM_HEIGHT),
    );
    raw.parse::<u16>().unwrap_or(20).clamp(0, 60)
}

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

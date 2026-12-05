//! `tracing` for Rust surfaces: stderr plus a daily file.
//!
//! Filter with `RUST_LOG`. The default is `info` for this crate and for the
//! surface's own crate, so a surface's own warnings reach its file. Prompt
//! text is never logged.
//!
//! A surface started by `open` or a login item has no terminal, so the file is
//! where its failures land; `eprintln!` would reach nobody.

use std::time::{Duration, Instant};

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// How many daily files a component keeps; older ones are deleted.
const KEEP_DAYS: usize = 14;

/// Where every Nerve log file on this machine is written.
pub fn dir() -> std::path::PathBuf {
    nerve_platform::logs::dir()
}

/// Install the global subscriber.
///
/// `component` names the file (`nerve-tmux.log`); `target` is the calling
/// crate's tracing target, `env!("CARGO_CRATE_NAME")`, so that crate's events
/// pass the default filter too.
pub fn init(component: &str, target: &str) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(default_directives(target)));

    let stderr = fmt::layer().with_writer(std::io::stderr).with_target(true);

    let directory = nerve_platform::logs::dir();
    let file_layer = std::fs::create_dir_all(&directory)
        .map_err(|error| error.to_string())
        .and_then(|()| {
            tracing_appender::rolling::Builder::new()
                .rotation(tracing_appender::rolling::Rotation::DAILY)
                .filename_prefix(format!("{component}.log"))
                .max_log_files(KEEP_DAYS)
                .build(&directory)
                .map_err(|error| error.to_string())
        })
        .map(|file| {
            fmt::layer()
                .with_writer(file)
                .with_ansi(false)
                .with_target(true)
        });
    let file_error = file_layer.as_ref().err().cloned();

    if let Err(error) = tracing_subscriber::registry()
        .with(filter)
        .with(stderr)
        .with(file_layer.ok())
        .try_init()
    {
        // Only a second `init` in one process gets here; the first one stands.
        tracing::warn!(%error, "logging was already initialised");
        return;
    }

    let path = directory.join(format!("{component}.log"));
    match file_error {
        None => tracing::info!(path = %path.display(), "logging"),
        Some(error) => tracing::warn!(%error, path = %path.display(), "no log file, stderr only"),
    }
}

/// `info` for the shared core and for the surface that called [`init`].
fn default_directives(target: &str) -> String {
    format!("nerve_surface_core=info,{target}=info")
}

/// Lets a failure that repeats every frame be logged once per window.
///
/// A ribbon repaints up to twenty times a second; a failing repaint must not
/// write twenty lines a second. The first failure logs at once, later ones
/// within [`Self::WINDOW`] are counted, and the next allowed line reports how
/// many were held back.
#[derive(Debug, Default)]
pub struct Throttle {
    last: Option<Instant>,
    suppressed: usize,
}

impl Throttle {
    /// At most one line per this much time.
    pub const WINDOW: Duration = Duration::from_secs(30);

    /// `Some(held back since the last line)` when this failure may be logged.
    pub fn allow(&mut self, now: Instant) -> Option<usize> {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) < Self::WINDOW)
        {
            self.suppressed += 1;
            return None;
        }
        self.last = Some(now);
        Some(std::mem::take(&mut self.suppressed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calling_surface_passes_the_default_filter() {
        assert_eq!(
            default_directives("nerve_macos_surface"),
            "nerve_surface_core=info,nerve_macos_surface=info"
        );
    }

    #[test]
    fn a_failure_every_frame_logs_once_per_window_and_counts_the_rest() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        assert_eq!(throttle.allow(start), Some(0));
        for frame in 1..=20 {
            assert_eq!(
                throttle.allow(start + Duration::from_millis(50 * frame)),
                None
            );
        }
        assert_eq!(throttle.allow(start + Throttle::WINDOW), Some(20));
        assert_eq!(throttle.allow(start + Throttle::WINDOW), None);
    }
}

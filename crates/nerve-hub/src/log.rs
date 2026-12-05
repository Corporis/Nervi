//! `tracing` for the hub process: stderr plus a daily file.
//!
//! Filter with `RUST_LOG` (standard, not `NERVE_*`). Default is
//! `nerve_hub=info`; `--verbose` raises it to `debug`. Prompt text is never
//! logged — only event names, producer keys, job ids, and counts.

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// How many daily log files the hub keeps; older ones are deleted.
const KEEP_DAYS: usize = 14;

/// Install the global subscriber. Safe to skip in tests (events become no-ops).
pub fn init(verbose: bool) {
    let default = if verbose {
        "nerve_hub=debug"
    } else {
        "nerve_hub=info"
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default));

    let stderr = fmt::layer().with_writer(std::io::stderr).with_target(true);

    // Daily files, the last two weeks kept.
    let file_layer = std::fs::create_dir_all(nerve_platform::logs::dir())
        .ok()
        .and_then(|()| {
            tracing_appender::rolling::Builder::new()
                .rotation(tracing_appender::rolling::Rotation::DAILY)
                .filename_prefix("nerve-hub.log")
                .max_log_files(KEEP_DAYS)
                .build(nerve_platform::logs::dir())
                .ok()
        })
        .map(|file| {
            fmt::layer()
                .with_writer(file)
                .with_ansi(false)
                .with_target(true)
        });

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(stderr)
        .with(file_layer)
        .try_init();

    tracing::info!(
        path = %nerve_platform::logs::dir().join("nerve-hub.log").display(),
        verbose,
        "logging"
    );
}

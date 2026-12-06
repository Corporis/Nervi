//! The sample jobs (`testkit::sample_jobs`, aged from now) as the frame the
//! hub would publish, on stdout: for a surface drawn outside Rust, such as
//! the VS Code view in `./scripts/nervi.sh --snapshot-vscode`. No socket.

use nervi_surface_core::testkit;
use time::OffsetDateTime;

fn main() {
    let jobs = testkit::sample_jobs(OffsetDateTime::now_utc());
    let raw = serde_json::json!({ "jobs": jobs }).to_string();
    println!("{}", testkit::frame_json(&raw));
}

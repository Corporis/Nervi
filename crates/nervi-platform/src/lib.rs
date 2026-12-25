//! OS-shaped primitives shared by `nervi-hub` and every surface.
//!
//! Two jobs, both too low-level to belong to a surface and too platform-shaped
//! to belong in the hub:
//!
//! - [`path`] — the wire semantics of a filesystem path. A snapshot's `cwd`
//!   arrives from whichever machine produced it, so a macOS surface routinely
//!   renders `C:\work\proj` and a hub on Windows renders `/Users/me/proj`. These
//!   helpers classify the *string*, never the host, which is also why every one
//!   of them is testable on any OS.
//! - [`pid`] — is that process still there?
//! - [`presence`] — is somebody at this machine?
//! - [`awake`] — the closed-lid lease Nervi.app hands its root helper.
//!
//! Nothing here knows about jobs, frames or HTTP.

pub mod awake;
pub mod logs;
pub mod path;
pub mod pid;
pub mod presence;

#[cfg(windows)]
pub mod thermal;

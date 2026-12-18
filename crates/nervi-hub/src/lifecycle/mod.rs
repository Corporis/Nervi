//! Subscription counts, notification routing and opening for others. Counts never stop the daemon.
pub mod activity;
mod opening;
pub mod refcount;
pub mod roster;

pub use activity::ActivityReport;
pub use refcount::{Presence, Subscription, Watchers};
pub use roster::{RosterGuard, SurfaceRoster};

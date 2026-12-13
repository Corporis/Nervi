//! Subscription counts and notification routing. Counts never stop the daemon.
pub mod activity;
pub mod refcount;
pub mod roster;

pub use activity::ActivityReport;
pub use refcount::{Presence, Subscription, Watchers};
pub use roster::{RosterGuard, SurfaceRoster};

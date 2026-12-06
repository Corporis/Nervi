//! The closed-lid lease between Nerve.app and its root helper
//! (`crates/nerve-awake-helper`).
//!
//! The app writes, as the logged-in user, the instant until which it wants a
//! closed lid held awake; the helper holds it while that instant is near and
//! ahead. A stopped or hung app stops refreshing, so its lease runs out by
//! itself within [`LEASE_MAX_SECS`].

/// Where the lease lives: a place both the user and root can reach.
pub const LEASE_DIR: &str = "/Users/Shared/Nerve";
pub const LEASE_PATH: &str = "/Users/Shared/Nerve/awake-lease";
/// How far ahead the app dates a lease.
pub const LEASE_SECS: i64 = 90;
/// The furthest ahead a lease may be and still count.
pub const LEASE_MAX_SECS: i64 = 120;

/// The lease text for one that ends at `expires` (Unix seconds).
pub fn lease_text(expires: i64) -> String {
    format!("{expires}\n")
}

/// Whether a lease reading `text` holds at `now` (Unix seconds).
pub fn lease_live(text: &str, now: i64) -> bool {
    text.trim()
        .parse::<i64>()
        .is_ok_and(|expires| expires > now && expires - now <= LEASE_MAX_SECS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lease_holds_only_while_it_is_near_and_ahead() {
        assert!(lease_live(&lease_text(1_090), 1_000));
        assert!(!lease_live(&lease_text(1_000), 1_000), "ended");
        assert!(!lease_live(&lease_text(1_121), 1_000), "too far ahead");
        assert!(!lease_live("soon", 1_000));
        assert!(!lease_live("", 1_000));
    }
}

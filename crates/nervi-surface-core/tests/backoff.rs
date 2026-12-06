//! `stream::Backoff` — how long to wait before the next attach.

use std::time::Duration;

use nervi_surface_core::stream::Backoff;

/// `0.5, 1, 2, 4, 8, 16, 30, 30`.
#[test]
fn test_consecutive_failures_double_up_to_a_thirty_second_cap() {
    let mut backoff = Backoff::new();

    let delays: Vec<Duration> = (0..8).map(|_| backoff.fail()).collect();

    assert_eq!(
        delays,
        vec![
            Duration::from_millis(500),
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
            Duration::from_secs(16),
            Duration::from_secs(30),
            Duration::from_secs(30),
        ]
    );
}

/// One success and the next outage starts over at 0.5s.
#[test]
fn test_a_success_resets_the_delay_to_the_first_step() {
    let mut backoff = Backoff::new();
    for _ in 0..5 {
        backoff.fail();
    }

    backoff.reset();

    assert_eq!(backoff.fail(), Duration::from_millis(500));
}

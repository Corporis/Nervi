//! `tmux.rs` — how a finished tmux invocation is classified.

use nervi_tmux_surface::tmux::TmuxError;

/// What tmux(1) prints when the socket is gone: the surface's cue to exit 0,
/// not an error it reports.
#[test]
fn test_no_server_running_is_recognised_as_server_gone() {
    let err = TmuxError::from_exit(1, "no server running on /private/tmp/tmux-501/default");

    assert!(matches!(err, TmuxError::ServerGone));
}

#[test]
fn test_any_other_failure_stays_a_refusal() {
    let err = TmuxError::from_exit(1, "unknown command: bogus");

    assert!(matches!(
        err,
        TmuxError::Refused { status: 1, ref stderr } if stderr == "unknown command: bogus"
    ));
}

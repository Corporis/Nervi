//! The single-surface lock, against real sockets.

use nervi_windows_surface::platform::instance::{Claim, LOCK_PORT, activate, claim};
use std::{
    io::ErrorKind,
    net::Ipv4Addr,
    thread,
    time::{Duration, Instant},
};

#[test]
fn the_owner_receives_activation_and_releases_the_loopback_lock_on_exit() {
    let owner = claim(0).expect("ephemeral loopback port");
    assert!(owner.may_stream());
    let Claim::Owned(listener) = owner else {
        panic!("expected to own the lock")
    };
    let address = listener.local_addr().unwrap();
    assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);

    let second = claim(address.port()).unwrap();
    assert!(matches!(second, Claim::Yield));
    assert!(!second.may_stream());
    activate(address.port()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match listener.accept() {
            Ok(_) => break,
            Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("expected one panel activation: {error}"),
        }
    }
    assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);

    drop(listener);
    assert!(claim(address.port()).unwrap().may_stream());
}

#[test]
fn the_lock_port_is_next_to_the_hubs_own() {
    assert_eq!(LOCK_PORT, nervi_surface_core::hub::PORT + 1);
}

//! A loopback listener owns the Windows tray and accepts second-launch activation.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};

/// One above the hub's own port, and deliberately adjacent to it: the two
/// locks are the same idea and should be findable together.
pub const LOCK_PORT: u16 = 17_891;

/// The answer to "may this process be the tray surface?".
#[derive(Debug)]
pub enum Claim {
    /// This process owns it. Hold the listener for as long as it runs.
    Owned(TcpListener),
    /// Another surface already has it: exit 0 having opened nothing.
    Yield,
}

impl Claim {
    /// Whether the caller may open the SSE stream.
    pub fn may_stream(&self) -> bool {
        matches!(self, Self::Owned(_))
    }
}

/// Take the lock, or stand down.
///
/// A port already in use is the expected second-instance answer, not an error.
/// Anything else — a sandbox that forbids binding, say — is returned so the
/// caller can decide; the composition root treats it as fail-open and carries
/// on, because a surface that cannot lock is still better than no surface.
pub fn claim(port: u16) -> io::Result<Claim> {
    let address = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port));
    match TcpListener::bind(address) {
        Ok(listener) => {
            listener.set_nonblocking(true)?;
            Ok(Claim::Owned(listener))
        }
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => Ok(Claim::Yield),
        Err(error) => Err(error),
    }
}

/// No payload, commands, or state: connecting only asks the owner to show itself.
pub fn activate(port: u16) -> io::Result<()> {
    TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        std::time::Duration::from_millis(500),
    )
    .map(|_| ())
}

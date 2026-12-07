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

/// A second launch can reveal the panel or follow the companion Settings link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Panel,
    Settings,
}
impl Activation {
    pub fn from_argument(value: &str) -> Option<Self> {
        value
            .trim_end_matches('/')
            .eq_ignore_ascii_case("nervi://settings")
            .then_some(Self::Settings)
    }
    pub fn read(mut socket: TcpStream) -> Self {
        use std::io::Read;
        let mut byte = [0];
        let _ = socket.set_read_timeout(Some(std::time::Duration::from_millis(300)));
        if socket.read(&mut byte).ok() == Some(1) && byte[0] == b'S' {
            Self::Settings
        } else {
            Self::Panel
        }
    }
    pub fn send(self, port: u16) -> io::Result<()> {
        use std::io::Write;
        let mut socket = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            std::time::Duration::from_millis(500),
        )?;
        if self == Self::Settings {
            socket.write_all(b"S")?;
        }
        Ok(())
    }
}
pub fn activate(port: u16) -> io::Result<()> {
    Activation::Panel.send(port)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_link_reaches_the_owner_and_ordinary_launch_still_opens_the_panel() {
        assert_eq!(
            Activation::from_argument("NERVI://Settings/"),
            Some(Activation::Settings)
        );
        assert_eq!(Activation::from_argument("nervi://settings/other"), None);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        for activation in [Activation::Panel, Activation::Settings] {
            activation
                .send(listener.local_addr().unwrap().port())
                .unwrap();
            assert_eq!(Activation::read(listener.accept().unwrap().0), activation);
        }
    }
}

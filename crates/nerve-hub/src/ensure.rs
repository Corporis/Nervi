//! The one process-starting entry point used by all surfaces.
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const HEALTH: &str = "http://127.0.0.1:17890/v1/health";
const SHUTDOWN: &str = "http://127.0.0.1:17890/v1/shutdown";
/// How long an older hub may take to drain and let go of the port.
const MAKE_WAY: Duration = Duration::from_secs(8);

/// Whether a compatible hub answers on the port.
pub fn probe() -> Result<bool, String> {
    running().map(|release| release.is_some())
}

/// The release of the compatible hub on the port; `None` when nothing
/// listens.
fn running() -> Result<Option<String>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
        .map_err(|e| e.to_string())?;
    let response = match client.get(HEALTH).send() {
        Ok(response) => response,
        Err(error) if error.is_connect() => return Ok(None),
        Err(error) => return Err(format!("hub health probe failed: {error}")),
    };
    let bytes = response.bytes().map_err(|e| e.to_string())?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "port 17890 is occupied by another service")?;
    if value["service"] != "nerve" || value["protocolVersion"] != 2 || value["ok"] != true {
        return Err("port 17890 is occupied by another service or an older Nerve hub; upgrade and restart it".into());
    }
    Ok(Some(
        value["release"].as_str().unwrap_or_default().to_string(),
    ))
}

/// `0.2.0` is older than `0.10.0`. A release that is not plain numbers is
/// never called older.
fn older(running: &str, own: &str) -> bool {
    let parse = |release: &str| -> Option<Vec<u64>> {
        release.split('.').map(|part| part.parse().ok()).collect()
    };
    match (parse(running), parse(own)) {
        (Some(running), Some(own)) => running < own,
        _ => false,
    }
}

/// Ask the hub on the port to stop, and wait until it has: `false` when it
/// refuses, and so stays.
fn replace_older(release: &str) -> Result<bool, String> {
    tracing::info!(
        running = release,
        own = crate::http::RELEASE,
        "asking an older hub to make way"
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let reply = client
        .post(SHUTDOWN)
        .send()
        .map_err(|error| format!("the running hub ({release}) would not stop: {error}"))?;
    if !reply.status().is_success() {
        tracing::warn!(status = %reply.status(), "the older hub refused to stop; keeping it");
        return Ok(false);
    }
    let deadline = Instant::now() + MAKE_WAY;
    // A hub on its way out may reset a probe: only a refused connection
    // says the port is free.
    while !matches!(running(), Ok(None)) {
        if Instant::now() >= deadline {
            return Err(format!("the running hub ({release}) did not stop"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(true)
}

/// Reuse the hub on the port, unless it is an older release: then it is
/// asked to stop and this one starts. A newer or equal hub is always reused,
/// so two installs never take turns replacing each other.
pub fn ensure() -> Result<(), String> {
    match running()? {
        Some(release) if older(&release, crate::http::RELEASE) => {
            if !replace_older(&release)? {
                return Ok(());
            }
        }
        Some(_) => return Ok(()),
        None => {}
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = Command::new(exe);
    command
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x00000008 | 0x00000200);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if probe()? {
            // Reap the bootstrap child after a competing hub wins, without owning the daemon.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if probe()? {
                return Ok(());
            }
            return Err(format!("hub exited before readiness: {status}"));
        }
        if Instant::now() >= deadline {
            return Err("hub did not become ready within five seconds".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::older;

    #[test]
    fn only_a_strictly_older_numeric_release_makes_way() {
        assert!(older("0.1.0", "0.2.0"));
        assert!(older("0.9.0", "0.10.0"));
        assert!(!older("0.2.0", "0.2.0"));
        assert!(!older("0.3.0", "0.2.0"));
        assert!(!older("", "0.2.0"));
        assert!(!older("0.2.0-beta", "0.3.0"));
    }
}

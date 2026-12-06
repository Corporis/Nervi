//! `pmset` and `ioreg`, the system's own tools for sleep and the lid.

use std::path::Path;
use std::process::Command;

const PMSET: &str = "/usr/bin/pmset";
const IOREG: &str = "/usr/sbin/ioreg";
/// Present while this helper has `disablesleep` set; `/var/run` is emptied
/// at boot, when the setting no longer matters.
const MARK: &str = "/var/run/app.nerve.Nerve.awake-held";

/// A previous run that died holding the lid is undone.
pub(crate) fn recover() {
    if Path::new(MARK).exists() {
        eprintln!("releasing the hold a previous run left");
        release();
    }
}

/// `disablesleep 1`; whether it took.
pub(crate) fn hold() -> bool {
    // Marked first: a crash between the two then still gets undone.
    if let Err(error) = std::fs::write(MARK, b"") {
        eprintln!("cannot mark the hold: {error}");
        return false;
    }
    let held = run(PMSET, &["-a", "disablesleep", "1"]).is_some();
    if !held {
        let _ = std::fs::remove_file(MARK);
    }
    held
}

/// `disablesleep 0`.
pub(crate) fn release() {
    if run(PMSET, &["-a", "disablesleep", "0"]).is_some() {
        let _ = std::fs::remove_file(MARK);
    }
}

/// Sleep now if the lid is shut and shutting it sleeps this Mac (no
/// external display keeps it running).
pub(crate) fn sleep_if_lid_closed() {
    let lid = run(IOREG, &["-r", "-k", "AppleClamshellState", "-d", "1"]);
    if lid.as_deref().is_some_and(lid_sleeps) {
        run(PMSET, &["sleepnow"]);
    }
}

fn lid_sleeps(ioreg: &str) -> bool {
    let says = |key: &str| {
        ioreg
            .lines()
            .any(|line| line.contains(&format!("\"{key}\" = Yes")))
    };
    says("AppleClamshellState") && says("AppleClamshellCausesSleep")
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    match Command::new(program).args(args).output() {
        Ok(output) if output.status.success() => {
            Some(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(output) => {
            eprintln!(
                "{program} {args:?} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
            None
        }
        Err(error) => {
            eprintln!("cannot run {program}: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::lid_sleeps;

    #[test]
    fn a_shut_lid_sleeps_only_when_shutting_it_would() {
        let shut = "  | {\n  |   \"AppleClamshellCausesSleep\" = Yes\n  |   \"AppleClamshellState\" = Yes\n";
        assert!(lid_sleeps(shut));
        let docked = shut.replacen("CausesSleep\" = Yes", "CausesSleep\" = No", 1);
        assert!(!lid_sleeps(&docked), "an external display keeps it running");
        let open = shut.replacen("State\" = Yes", "State\" = No", 1);
        assert!(!lid_sleeps(&open));
        assert!(!lid_sleeps(""));
    }
}

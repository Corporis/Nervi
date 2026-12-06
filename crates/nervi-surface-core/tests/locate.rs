//! `locate.rs` — finding the hub binary.
//!
//! The rule under test is the *order*: install directories first, then a
//! `cargo install`, then whatever the user's shell would have found. First hit
//! wins, and not finding it is a fail-open state rather than an error (spec
//! Open questions 1).
//!
//! That rule is the same on every platform, so the bulk of this file injects
//! its own directory list through `with_fixed_directories` and never names a
//! real one. One small test at the end pins what a Unix actually searches;
//! it is the only part that knows an OS.
//!
//! Determinism: a fake probe over a literal path set, an injected home, no
//! filesystem, no `PATH`, no clock, no socket.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nervi_surface_core::locate::{BINARY, BinaryProbe, HubLocator};

const HOME: &str = "/Users/tester";

/// The two injected install directories, standing in for whatever a platform
/// really uses.
fn install_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/install/first"),
        PathBuf::from("/install/second"),
    ]
}

fn first() -> PathBuf {
    PathBuf::from("/install/first").join(BINARY)
}

fn second() -> PathBuf {
    PathBuf::from("/install/second").join(BINARY)
}

fn cargo() -> PathBuf {
    PathBuf::from(HOME).join(".cargo/bin").join(BINARY)
}

fn from_path() -> PathBuf {
    PathBuf::from("/Users/tester/bin").join(BINARY)
}

/// Every path the locator probed, in order — shared with the test after the
/// probe has been moved into the locator.
type Asked = Rc<RefCell<Vec<PathBuf>>>;

/// A filesystem that exists only in this file.
struct FakeProbe {
    executable: Vec<PathBuf>,
    on_path: Option<PathBuf>,
    asked: Asked,
}

impl FakeProbe {
    fn new(executable: &[PathBuf], on_path: Option<PathBuf>) -> (Self, Asked) {
        let asked: Asked = Rc::new(RefCell::new(Vec::new()));
        let probe = Self {
            executable: executable.to_vec(),
            on_path,
            asked: Rc::clone(&asked),
        };
        (probe, asked)
    }
}

impl BinaryProbe for FakeProbe {
    fn is_executable(&self, path: &Path) -> bool {
        self.asked.borrow_mut().push(path.to_path_buf());
        self.executable.iter().any(|known| known == path)
    }

    fn on_path(&self, name: &str) -> Option<PathBuf> {
        assert_eq!(name, BINARY, "PATH is searched for the hub binary only");
        self.on_path.clone()
    }
}

fn locate(executable: &[PathBuf], on_path: Option<PathBuf>) -> Option<PathBuf> {
    let (probe, _) = FakeProbe::new(executable, on_path);
    HubLocator::with_fixed_directories(probe, HOME, install_dirs()).locate()
}

fn probed(executable: &[PathBuf], on_path: Option<PathBuf>) -> Vec<PathBuf> {
    let (probe, asked) = FakeProbe::new(executable, on_path);
    let _ = HubLocator::with_fixed_directories(probe, HOME, install_dirs()).locate();

    asked.borrow().clone()
}

// ── Discovery order ─────────────────────────────────────────────────────────

/// Acceptance A3: only `PATH` answers, so `PATH` is what the surface uses.
#[test]
fn test_path_is_the_last_resort() {
    let found = locate(&[], Some(from_path()));

    assert_eq!(found, Some(from_path()));
}

#[test]
fn test_nothing_installed_locates_nothing() {
    assert_eq!(locate(&[], None), None);
}

// ── How the search asks ─────────────────────────────────────────────────────

#[test]
fn test_the_candidates_are_probed_in_order() {
    let asked = probed(&[], None);

    assert_eq!(asked, vec![first(), second(), cargo()]);
}

/// A hit short-circuits: a locator that already found the first hub must not
/// go on touching the filesystem.
#[test]
fn test_a_hit_stops_the_search() {
    let asked = probed(&[first(), second(), cargo()], Some(from_path()));

    assert_eq!(asked, vec![first()]);
}

// ── A bundled fallback ──────────────────────────────────────────────────────

fn bundled() -> PathBuf {
    PathBuf::from("/bundle/Contents/MacOS").join(BINARY)
}

fn locate_with_fallback(
    executable: &[PathBuf],
    on_path: Option<PathBuf>,
) -> (Option<PathBuf>, Vec<PathBuf>) {
    let (probe, asked) = FakeProbe::new(executable, on_path);
    let found = HubLocator::with_fixed_directories(probe, HOME, install_dirs())
        .with_fallback("/bundle/Contents/MacOS")
        .locate();
    let asked = asked.borrow().clone();
    (found, asked)
}

/// An installed hub, even one only `PATH` finds, outranks the bundled copy.
#[test]
fn test_an_installed_hub_outranks_the_fallback() {
    let (found, asked) = locate_with_fallback(&[bundled()], Some(from_path()));

    assert_eq!(found, Some(from_path()));
    assert_eq!(asked, vec![first(), second(), cargo()]);
}

/// The fallback is asked once, last, and only when everything else missed.
#[test]
fn test_the_fallback_is_the_last_resort() {
    let (found, asked) = locate_with_fallback(&[bundled()], None);

    assert_eq!(found, Some(bundled()));
    assert_eq!(asked, vec![first(), second(), cargo(), bundled()]);
    assert_eq!(locate_with_fallback(&[], None).0, None);
}

/// A release bundle's own hub is asked before any install.
#[test]
fn test_a_first_directory_outranks_every_install() {
    let (probe, asked) = FakeProbe::new(&[first(), bundled()], None);
    let found = HubLocator::with_fixed_directories(probe, HOME, install_dirs())
        .with_first("/bundle/Contents/MacOS")
        .locate();

    assert_eq!(found, Some(bundled()));
    assert_eq!(*asked.borrow(), vec![bundled()]);
}

// ── What each platform really searches ──────────────────────────────────────

#[cfg(unix)]
#[test]
fn test_unix_searches_both_homebrew_prefixes_in_order() {
    use nervi_surface_core::locate::platform_fixed_directories;

    assert_eq!(
        platform_fixed_directories(),
        vec![
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ],
        "Apple silicon Homebrew first, Intel Homebrew second"
    );
}

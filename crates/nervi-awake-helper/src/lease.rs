//! Reading the app's lease, and only one the logged-in user wrote.

use std::os::unix::fs::MetadataExt;
use std::time::{SystemTime, UNIX_EPOCH};

use nervi_platform::awake::{LEASE_PATH, lease_live};

/// Whether the console user's lease holds now. A link, another user's file or
/// no one at the console holds nothing.
pub(crate) fn live() -> bool {
    let Ok(console) = std::fs::metadata("/dev/console") else {
        return false;
    };
    let Ok(meta) = std::fs::symlink_metadata(LEASE_PATH) else {
        return false;
    };
    if !owned_file(meta.is_file(), meta.uid(), console.uid()) {
        return false;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    std::fs::read_to_string(LEASE_PATH).is_ok_and(|text| lease_live(&text, now))
}

/// A plain file of the user at the console; root at the console is the
/// login window, not a user.
fn owned_file(is_file: bool, owner: u32, console: u32) -> bool {
    is_file && console != 0 && owner == console
}

#[cfg(test)]
mod tests {
    use super::owned_file;

    #[test]
    fn only_the_console_users_plain_file_counts() {
        assert!(owned_file(true, 501, 501));
        assert!(!owned_file(true, 502, 501), "another user");
        assert!(!owned_file(false, 501, 501), "not a plain file");
        assert!(!owned_file(true, 0, 0), "nobody logged in");
    }
}

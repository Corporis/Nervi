//! Bringing the Terminal.app tab on a tty forward, as `ActionService.swift`
//! does: `NSAppleScript`, so the Automation prompt names this app.
#![allow(unsafe_code)]

use objc2::AnyThread;
use objc2_foundation::{NSAppleScript, NSDictionary, NSString};

/// Selects the Terminal tab on `{device}`; `true` when it found one.
const SCRIPT: &str = r#"tell application "Terminal"
  if not running then return false
  repeat with w in windows
    repeat with t in tabs of w
      if tty of t is "{device}" then
        set selected tab of w to t
        set index of w to 1
        activate
        return true
      end if
    end repeat
  end repeat
  return false
end tell"#;

/// `device` must already be a bare tty path
/// (`nerve_surface_core::open::landing` hands over nothing else): it is
/// interpolated into the script.
pub(crate) fn focus(device: &str) -> bool {
    let source = NSString::from_str(&SCRIPT.replace("{device}", device));
    let Some(script) = NSAppleScript::initWithSource(NSAppleScript::alloc(), &source) else {
        tracing::error!(device, "cannot build the Terminal script");
        return false;
    };
    let mut error: Option<objc2::rc::Retained<NSDictionary<NSString, objc2::runtime::AnyObject>>> =
        None;
    // SAFETY: `error` has the generic type the method documents.
    let result = unsafe { script.executeAndReturnError(Some(&mut error)) };
    if let Some(error) = error {
        tracing::warn!(device, error = ?error, "Terminal did not select the tab");
        return false;
    }
    result.booleanValue() != 0
}

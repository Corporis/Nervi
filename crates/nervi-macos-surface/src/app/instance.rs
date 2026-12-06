//! Reserve the menu-bar instance before installing its ribbon or hub reader.
//! Requests from other launches enter the same queue as the tray menu.
#![allow(unsafe_code)]
use async_channel::Sender;
use objc2_core_foundation::{
    CFData, CFMessagePort, CFRetained, CFRunLoop, CFString, kCFRunLoopCommonModes,
};
use std::{ffi::c_void, ptr, sync::OnceLock};

use super::TrayCommand;

static COMMANDS: OnceLock<Sender<TrayCommand>> = OnceLock::new();
pub(super) struct Instance(CFRetained<CFMessagePort>);

pub(super) fn claim(
    commands: Sender<TrayCommand>,
    settings: bool,
) -> Result<Option<Instance>, String> {
    let name = CFString::from_str("app.nervi.menu.launch");
    // SAFETY: receive uses the tray sender on the main run loop and no context pointer.
    let port = unsafe {
        CFMessagePort::new_local(
            None,
            Some(&name),
            Some(receive),
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    if let Some(port) = port {
        COMMANDS
            .set(commands)
            .map_err(|_| "Nervi is already listening for launches.")?;
        let source = CFMessagePort::new_run_loop_source(None, Some(&port), 0)
            .ok_or("Could not listen for Nervi launches.")?;
        let main = CFRunLoop::main().ok_or("Could not find the main run loop.")?;
        // SAFETY: Core Foundation owns the common-modes constant for the process lifetime.
        main.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
        return Ok(Some(Instance(port)));
    }
    let primary = CFMessagePort::new_remote(None, Some(&name))
        .ok_or("Could not reach the running Nervi app.")?;
    // SAFETY: the message id carries the action. There is no payload or reply.
    let status =
        unsafe { primary.send_request(i32::from(settings), None, 2., 0., None, ptr::null_mut()) };
    if status != 0 {
        return Err(format!(
            "Could not reopen Nervi (message port status {status})."
        ));
    }
    Ok(None)
}

unsafe extern "C-unwind" fn receive(
    _: *mut CFMessagePort,
    action: i32,
    _: *const CFData,
    _: *mut c_void,
) -> *const CFData {
    if let Some(commands) = COMMANDS.get() {
        let command = if action == 1 {
            TrayCommand::Settings
        } else {
            TrayCommand::Show
        };
        let _ = commands.try_send(command);
    }
    ptr::null()
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.0.invalidate();
    }
}

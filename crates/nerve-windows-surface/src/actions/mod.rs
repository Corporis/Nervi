//! The Windows half of what a row may do: the system shell and clipboard.
//!
//! What to do, and the invariant-6 rule that it is only ever Open, Copy or
//! Log, lives in [`nerve_surface_core::action`]; these are its ports.

pub mod clipboard;
pub mod shell;

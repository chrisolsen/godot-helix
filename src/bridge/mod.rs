//! Godot-side plumbing for the controller.
//!
//! - `input`: Godot `InputEventKey` to [`crate::keys::KeyEvent`].
//! - `port` / `port_impl`: the `TextEditorPort` trait over `CodeEdit`, which
//!   `helix_controller::mirror` drives.
//! - `codec`: integer and column conversions.
//! - `code_edit_ext`: fold-aware `CodeEdit` helpers.
//! - `clipboard`: the system clipboard.
//! - `godot_calls`: small wrappers over Godot calls.

pub(crate) mod clipboard;
pub(crate) mod code_edit_ext;
pub(crate) mod codec;
pub(crate) mod godot_calls;
pub(crate) mod input;
pub(crate) mod port;
pub(crate) mod port_impl;

//! Visual subsystems and their coordinator.
//!
//! Each subsystem is a self-contained Godot node (or plain struct) injected
//! into the CodeEdit by [`coordinator::UiCoordinator`]:
//!
//! - [`status_bar`]: the mode, pending keys, messages and prompts.
//! - [`cursor_shape`]: the animated block/bar cursor overlay.
//! - [`line_numbers`]: relative/hybrid numbers beside Godot's own gutters.
//! - [`native_caret`]: Godot's own caret, shown for extra selections.
//! - [`soft_keyboard`]: Android's on-screen keyboard in Insert mode.
//!
//! [`crate::types::UiSnapshot`] is the data contract between the controller
//! and the UI, built once per keystroke and passed to [`UiCoordinator::update`].

mod coordinator;
pub(crate) mod cursor_shape;
mod line_numbers;
mod native_caret;
mod soft_keyboard;
mod status_bar;

pub(crate) use coordinator::UiCoordinator;
pub(crate) use cursor_shape::CursorColorMap;

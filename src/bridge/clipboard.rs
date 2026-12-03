//! Clipboard abstraction for testability.
//!
//! Production: [`GodotClipboard`] delegates to `DisplayServer::singleton()`.

use godot::classes::DisplayServer;
use godot::prelude::*;

/// System clipboard abstraction.
pub(crate) trait ClipboardPort {
    fn read(&self) -> String;
    fn write(&mut self, text: &str);
}

/// Production clipboard backed by Godot's [`DisplayServer`].
pub(crate) struct GodotClipboard;

impl ClipboardPort for GodotClipboard {
    fn read(&self) -> String {
        DisplayServer::singleton().clipboard_get().to_string()
    }

    fn write(&mut self, text: &str) {
        DisplayServer::singleton().clipboard_set(&GString::from(text));
    }
}

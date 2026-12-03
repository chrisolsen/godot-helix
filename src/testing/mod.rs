//! Test infrastructure: `MockTextEdit`, a pure-Rust stand-in for Godot's
//! `CodeEdit`, for testing the editor mirror without the Godot runtime.

// A full model of `CodeEdit` (undo groups, folds, wrap, the viewport);
// the mirror tests use only part of it.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) mod mock_text_edit;

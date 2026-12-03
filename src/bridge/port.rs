//! `TextEditorPort` — abstraction over Godot's CodeEdit for testability.
//!
//! Trait hierarchy:
//!
//! - **`TextEditorPort`** (39 methods): core text editing (required).
//! - **`IdeCapable`** (7 methods, default no-ops): autocomplete/hints.
//! - **`NavigationCapable`** (2 methods, default no-ops) — go-to-definition, hover docs.
//!
//! Production: `CodeEditPort` (in `port_impl.rs`) implements all four.
//! Tests: `MockTextEdit` implements `TextEditorPort`; the
//! other extension traits mostly use their default no-op bodies.

use crate::types::CharLineCol;

/// Core text editor abstraction used by the effect dispatch layer.
///
/// Mirrors Godot's CodeEdit API with Rust-native types (`String`/`&str`
/// instead of `GString`). Only methods called through the trait abstraction
/// during effect dispatch are included — methods called directly on
/// `Gd<CodeEdit>` (e.g. `get_line_count`, `has_selection`) are intentionally
/// omitted to keep the mock surface small.
pub(crate) trait TextEditorPort {
    fn get_line(&self, line: i32) -> String;

    /// Coordinate-addressed insert — no caret/selection involvement.
    fn insert_text(&mut self, text: &str, line: i32, col: i32);
    /// Coordinate-addressed removal — no caret/selection involvement.
    fn remove_text(&mut self, from_line: i32, from_col: i32, to_line: i32, to_col: i32);

    fn get_caret_line(&self) -> i32;
    fn get_caret_column(&self) -> i32;

    fn deselect(&mut self);
    /// Like `select`, but targets a specific caret index (for multi-caret).
    fn select_for_caret(&mut self, from: CharLineCol, to: CharLineCol, caret_index: i32);

    /// Returns the new caret index, or -1 on failure.
    fn add_caret(&mut self, line: i32, col: i32) -> i32;
    fn remove_secondary_carets(&mut self);
    fn get_caret_count(&self) -> i32;

    /// Get caret line for a specific caret index (multi-cursor import).
    fn get_caret_line_for(&self, caret_idx: i32) -> i32;
    /// Get caret column for a specific caret index (multi-cursor import).
    fn get_caret_column_for(&self, caret_idx: i32) -> i32;
    /// Where caret `caret_idx`'s selection started, or `None` with no selection.
    fn selection_origin_for(&self, caret_idx: i32) -> Option<CharLineCol>;

    /// Set caret line for a specific caret index (multi-cursor sync).
    fn set_caret_line_for(&mut self, line: i32, caret_idx: i32);
    /// Set caret column for a specific caret index (multi-cursor sync).
    fn set_caret_column_for(&mut self, col: i32, caret_idx: i32);

    /// Groups subsequent edits into a single undo step. Nesting is supported.
    fn begin_complex_operation(&mut self);
    fn end_complex_operation(&mut self);

    fn begin_multicaret_edit(&mut self);
    fn end_multicaret_edit(&mut self);
}

// Extension traits: optional capabilities with default no-op bodies so that
// test mocks implement only what they model.

/// IDE autocomplete/hint integration. Default no-ops for test mocks.
pub(crate) trait IdeCapable: TextEditorPort {
    fn cancel_code_completion(&mut self) {}
    fn completion_popup_open(&self) -> bool {
        false
    }
    fn request_code_completion(&mut self, _force: bool) {}
}

/// LSP navigation: go-to-definition and hover documentation.
///
/// The production implementation (`CodeEditPort`) emits Godot signals
/// (`symbol_lookup`, `symbol_hovered`) that `ScriptTextEditor` listens on
/// to trigger the actual language server actions.
pub(crate) trait NavigationCapable: TextEditorPort {
    fn emit_symbol_lookup(&mut self, _symbol: &str, _line: i32, _col: i32) {}

    /// Show documentation tooltip for the symbol at the given position.
    fn show_documentation_tooltip(&mut self, _symbol: &str, _line: i32, _col: i32) {}
}

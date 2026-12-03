//! `TextEditorPort` implementation: `CodeEditPort` newtype over `Gd<CodeEdit>`.
//!
//! The newtype is necessary because implementing a trait directly on
//! `Gd<CodeEdit>` causes infinite recursion: trait method names shadow the
//! identically-named Godot-generated inherent methods, so `self.get_text()`
//! calls the trait method instead of the Godot FFI method. The newtype
//! breaks this ambiguity — `self.0.get_text()` always resolves to Godot.

use godot::classes::{CodeEdit, EditorInterface, InputEventShortcut};
use godot::prelude::*;

use super::code_edit_ext::CodeEditExt;
use super::port::{IdeCapable, NavigationCapable, TextEditorPort};
use crate::bridge::godot_calls;

// ── Pre-dispatch snapshots ───────────────────────────────────────────────
//
// Captured once before effect dispatch to avoid repeated FFI round-trips.

/// Snapshot of auto-brace completion state captured from a `CodeEdit`.
///
pub(crate) struct CodeEditPort<'a>(
    pub(crate) &'a mut Gd<CodeEdit>,
    pub(crate) &'a mut Vec<crate::plugin::PendingUiAction>,
);

// All TextEditorPort methods are 1:1 delegations to `self.0` (the Godot FFI).
// No comments on individual methods — see `port.rs` for the trait-level docs.

impl TextEditorPort for CodeEditPort<'_> {
    fn get_line(&self, line: i32) -> String {
        self.0.get_line(line).to_string()
    }

    fn insert_text(&mut self, text: &str, line: i32, col: i32) {
        self.0.insert_text(&GString::from(text), line, col);
    }

    fn remove_text(&mut self, from_line: i32, from_col: i32, to_line: i32, to_col: i32) {
        self.0.remove_text(from_line, from_col, to_line, to_col);
    }

    fn get_caret_line(&self) -> i32 {
        self.0.get_caret_line()
    }

    fn get_caret_column(&self) -> i32 {
        self.0.get_caret_column()
    }

    fn deselect(&mut self) {
        self.0.deselect();
    }

    fn select_for_caret(
        &mut self,
        from: crate::types::CharLineCol,
        to: crate::types::CharLineCol,
        caret_index: i32,
    ) {
        self.0
            .select_ex(from.line, from.col, to.line, to.col)
            .caret_index(caret_index)
            .done();
    }

    fn add_caret(&mut self, line: i32, col: i32) -> i32 {
        self.0.add_caret(line, col)
    }

    fn remove_secondary_carets(&mut self) {
        self.0.remove_secondary_carets();
    }

    fn get_caret_count(&self) -> i32 {
        self.0.get_caret_count()
    }

    fn get_caret_line_for(&self, caret_idx: i32) -> i32 {
        self.0.get_caret_line_ex().caret_index(caret_idx).done()
    }

    fn get_caret_column_for(&self, caret_idx: i32) -> i32 {
        self.0.get_caret_column_ex().caret_index(caret_idx).done()
    }

    fn selection_origin_for(&self, caret_idx: i32) -> Option<crate::types::CharLineCol> {
        if !self.0.has_selection_ex().caret_index(caret_idx).done() {
            return None;
        }
        Some(crate::types::CharLineCol::new(
            self.0
                .get_selection_origin_line_ex()
                .caret_index(caret_idx)
                .done(),
            self.0
                .get_selection_origin_column_ex()
                .caret_index(caret_idx)
                .done(),
        ))
    }

    fn set_caret_line_for(&mut self, line: i32, caret_idx: i32) {
        self.0
            .set_caret_line_ex(line)
            .adjust_viewport(false)
            .caret_index(caret_idx)
            .done();
    }

    fn set_caret_column_for(&mut self, col: i32, caret_idx: i32) {
        self.0
            .set_caret_column_ex(col)
            .adjust_viewport(false)
            .caret_index(caret_idx)
            .done();
    }

    fn begin_complex_operation(&mut self) {
        self.0.begin_complex_operation();
    }

    fn end_complex_operation(&mut self) {
        self.0.end_complex_operation();
    }

    fn begin_multicaret_edit(&mut self) {
        self.0.begin_multicaret_edit();
    }

    fn end_multicaret_edit(&mut self) {
        self.0.end_multicaret_edit();
    }
}

impl IdeCapable for CodeEditPort<'_> {
    fn cancel_code_completion(&mut self) {
        self.0.cancel_code_completion();
    }

    fn completion_popup_open(&self) -> bool {
        self.0.completion_popup_open()
    }

    fn request_code_completion(&mut self, force: bool) {
        self.0.request_code_completion_ex().force(force).done();
    }
}

impl NavigationCapable for CodeEditPort<'_> {
    fn emit_symbol_lookup(&mut self, symbol: &str, line: i32, col: i32) {
        self.0.emit_signal(
            "symbol_lookup",
            &[symbol.to_variant(), line.to_variant(), col.to_variant()],
        );
    }

    fn show_documentation_tooltip(&mut self, symbol: &str, line: i32, col: i32) {
        // Tier 1 (Godot 4.7+): Synthesize an InputEventShortcut for
        // SHOW_TOOLTIP_AT_CARET. The shortcut "script_text_editor/show_tooltip"
        // is only registered in Godot 4.7+; its presence acts as implicit
        // version detection. When ScriptTextEditor receives this shortcut, it
        // calls _show_symbol_tooltip(p_shortcut=true), which:
        //   - Bypasses the is_anything_pressed() guard in make_tooltip
        //   - Positions the tooltip at the caret (not the mouse)
        //   - Works on Wayland/X11/macOS/Windows identically
        // Pattern proven by trigger_script_editor_close() in editor_host.rs.
        let editor_iface = EditorInterface::singleton();
        if let Some(mut settings) = editor_iface.get_editor_settings() {
            if let Some(shortcut) =
                godot_calls::get_shortcut(&mut settings, godot_calls::SHORTCUT_SHOW_TOOLTIP)
            {
                if let Some(mut viewport) = editor_iface
                    .get_base_control()
                    .and_then(|ctrl| ctrl.get_viewport())
                {
                    let mut event: Gd<InputEventShortcut> = InputEventShortcut::new_gd();
                    event.set_shortcut(&shortcut);
                    viewport.call_deferred("push_input", &[event.to_variant(), false.to_variant()]);
                    log::debug!("show_documentation_tooltip: shortcut synthesis for '{symbol}'");
                    return;
                }
            }
        }

        // Tier 2 (Godot ≤4.6): Deferred tooltip emission.
        // Compute the warp position but do NOT warp or emit a signal here.
        // Instead, push a PendingUiAction::ShowTooltip for the plugin layer
        // to pick up after dispatch completes.
        let rect_local = self.0.get_rect_at_line_column(line, col);

        let warp_pos = if rect_local.position.x == -1 && rect_local.position.y == -1 {
            log::trace!("show_documentation_tooltip: off-screen sentinel, no warp_pos");
            None
        } else {
            let pos_local =
                Vector2::new(rect_local.position.x as f32, rect_local.position.y as f32);
            let transform = self.0.get_global_transform();
            let pos_global = transform * pos_local;

            if !pos_global.x.is_nan() && !pos_global.y.is_nan() {
                let warp_x = super::codec::f32_to_i32_sat(pos_global.x);
                let warp_y =
                    super::codec::f32_to_i32_sat(pos_global.y + rect_local.size.y as f32 / 2.0);
                Some(Vector2i::new(warp_x, warp_y))
            } else {
                None
            }
        };

        self.1.push(crate::plugin::PendingUiAction::ShowTooltip {
            symbol: symbol.to_string(),
            line,
            col,
            warp_pos,
        });

        log::debug!(
            "show_documentation_tooltip: stored pending tooltip for '{symbol}' \
             (shortcut unavailable — plugin layer will emit)"
        );
    }
}

//! Lifecycle manager for the plugin's UI overlays on a `CodeEdit`.
//!
//! Each overlay (cursor, status bar, line numbers) is
//! a separate Godot node or plain-Rust struct. This coordinator owns them all
//! behind `Option<Gd<T>>` slots so that attach/detach is atomic: either all
//! overlays exist, or none do. The `update()` method is called once per
//! keystroke with a `UiSnapshot` and fans out to each subsystem.

use godot::classes::text_edit::CaretType;
use godot::classes::{CodeEdit, Node};
use godot::prelude::*;

use super::cursor_shape::{compute_cursor_geometry, VimCursor};
use super::line_numbers::LineNumberManager;
use super::native_caret::NativeCaretColor;
use super::soft_keyboard::SoftKeyboard;
use super::status_bar::{self, VimStatusBar};
use super::CursorColorMap;
use crate::types::{CharLineCol, CursorStyle, Mode, StatusMessage, UiSnapshot};

// ─────────────────────────────────────────────────────────────────────────────
// Overlay-validity guard
// ─────────────────────────────────────────────────────────────────────────────

/// Run `body` only when the overlay slot is Some AND its node is still alive.
/// Foreign-editor frees auto-free our overlay CHILDREN while these Option<Gd<T>>
/// slots still hold dangling handles; calling bind_mut()/set_visible() on them
/// panics with "... after it has been freed". This guard makes every access safe.
macro_rules! with_valid_overlay {
    ($slot:expr, |$node:ident| $body:expr) => {
        if let Some(ref mut $node) = $slot {
            if $node.is_instance_valid() {
                $body
            } else {
                log::warn!("overlay access skipped: instance freed");
            }
        }
    };
}

/// Helper alternative for sites where the macro causes borrow-checker conflicts.
/// Returns `Some(&mut Gd<T>)` only when the slot is occupied and the node is live.
fn valid_mut<T: godot::prelude::GodotClass>(slot: &mut Option<Gd<T>>) -> Option<&mut Gd<T>> {
    match slot {
        Some(g) if g.is_instance_valid() => Some(g),
        Some(_) => {
            log::warn!("overlay access skipped: instance freed");
            None
        }
        None => None,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Sub-structs
// ─────────────────────────────────────────────────────────────────────────────

/// Editor properties we override on attach and must restore on detach.
#[derive(Default)]
struct SavedEditorState {
    caret_type: Option<CaretType>,
}

/// Per-frame dirty cache. Prevents redundant overlay repaints by comparing
/// the current snapshot against the previous one.
struct DirtyCache {
    last_mode: Option<Mode>,
    /// Stores the full value (not just is_none) so an unchanged persistent
    /// message like `Info("3 lines yanked")` doesn't trigger a repaint every
    /// keystroke.
    last_message: StatusMessage,
    last_recording: Option<char>,
    last_pending_keys: Option<String>,
    cached_visual_head: Option<CharLineCol>,
}

impl Default for DirtyCache {
    fn default() -> Self {
        Self {
            last_mode: None,
            last_message: StatusMessage::None,
            last_recording: None,
            last_pending_keys: None,
            cached_visual_head: None,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// UiCoordinator
// ─────────────────────────────────────────────────────────────────────────────

/// Remove orphaned overlay nodes from a previous attach that didn't clean up
/// (panic during attach, hot-reload, crash recovery). One pass over the
/// editor's children covers all plugin-registered overlay types.
fn remove_orphaned_overlays(editor: &Gd<CodeEdit>) {
    const OVERLAY_CLASSES: &[&str] = &["VimCursor", "VimStatusBar", "LineNumberManager"];
    let editor_node = editor.clone().upcast::<Node>();
    for child in editor_node.get_children().iter_shared() {
        let class_name = child.get_class().to_string();
        if OVERLAY_CLASSES.contains(&class_name.as_str()) {
            log::warn!(
                "ui::attach: removing orphaned {} (instance #{})",
                class_name,
                child.instance_id().to_i64()
            );
            let mut orphan = child;
            if let Some(mut parent) = orphan.get_parent() {
                parent.remove_child(&orphan);
            }
            orphan.queue_free();
        }
    }
}

pub(crate) struct UiCoordinator {
    status_bar: Option<Gd<VimStatusBar>>,
    cursor: Option<Gd<VimCursor>>,
    line_numbers: Option<Gd<LineNumberManager>>,
    saved: SavedEditorState,
    native_caret: NativeCaretColor,
    soft_keyboard: SoftKeyboard,
    /// When false, the native Godot caret is used instead of VimCursor.
    /// Toggled by user settings; requires swapping caret_color overrides.
    cursor_enabled: bool,
    cache: DirtyCache,
    shaped_cache: super::cursor_shape::ShapedTextCache,
}

impl UiCoordinator {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            status_bar: None,
            cursor: None,
            line_numbers: None,
            saved: SavedEditorState::default(),
            native_caret: NativeCaretColor::default(),
            soft_keyboard: SoftKeyboard::default(),
            cursor_enabled: true,
            cache: DirtyCache::default(),
            shaped_cache: super::cursor_shape::ShapedTextCache::new(),
        }
    }

    /// Inject all UI overlays into `editor`. Also hides the native caret and
    /// cleans up orphaned overlay nodes from a previous session that didn't
    /// detach cleanly (e.g. editor reload, crash recovery).
    pub(crate) fn attach(&mut self, editor: &mut Gd<CodeEdit>) {
        log::debug!("ui::attach: editor=#{}", editor.instance_id().to_i64());

        // ── 0. Remove orphaned overlays from previous attach ──────────
        remove_orphaned_overlays(editor);

        // ── 1. Status bar ────────────────────────────────────────────────
        let bar = VimStatusBar::new_alloc();
        status_bar::inject_status_bar(editor, &bar);
        self.status_bar = Some(bar);

        // ── 2. Cursor ────────────────────────────────────────────────────
        let mut cursor = VimCursor::new_alloc();
        editor.add_child(&cursor.clone().upcast::<Node>());
        // Snap immediately -- without this the cursor lerps from (0,0).
        // This geometry is computed with no visual override (no snapshot exists
        // yet), a different provenance from the keystroke and scroll sites.
        // That is safe only because `positioned` is still false here, which
        // forces set_target's animate branch regardless of `logical`.
        if let Some(geom) = compute_cursor_geometry(&mut self.shaped_cache, editor, None) {
            let mut vim_cursor = cursor.bind_mut();
            vim_cursor.set_target(&geom);
            vim_cursor.force_snap();
        }
        self.cursor = Some(cursor);
        self.cursor_enabled = true;

        // ── 3. Hide native caret ─────────────────────────────────────────
        // Saves the existing override (or None for theme-inherited) so detach
        // can restore the original behavior without leaking our transparent
        // override into future theme changes.
        self.native_caret.attach(editor);

        // ── 3b. Cache caret type ───────────────────────────────────────
        self.saved.caret_type = Some(editor.get_caret_type());
        self.soft_keyboard.attach(editor);

        // ── 4. Line numbers ─────────────────────────────────────────────
        let mut line_numbers = LineNumberManager::new_alloc();
        editor.add_child(&line_numbers.clone().upcast::<Node>());
        line_numbers.bind_mut().attach(editor.clone());
        self.line_numbers = Some(line_numbers);
    }

    /// Remove all overlays and restore the editor to its pre-attach state.
    pub(crate) fn detach(&mut self, editor: &mut Gd<CodeEdit>) {
        log::debug!("ui::detach: editor=#{}", editor.instance_id().to_i64());
        // ── 1. Line numbers ──────────────────────────────────────────────
        with_valid_overlay!(self.line_numbers, |ln| {
            ln.bind_mut().detach();
        });
        remove_and_free(&mut self.line_numbers);

        // ── 2. Cursor ────────────────────────────────────────────────────
        remove_and_free(&mut self.cursor);

        self.native_caret.detach(editor);

        if let Some(caret_type) = self.saved.caret_type.take() {
            editor.set_caret_type(caret_type);
        }
        self.soft_keyboard.detach(editor);

        // ── 3. Status bar ────────────────────────────────────────────────
        // The recording-indicator tween runs in an infinite loop. It must be
        // killed before freeing the node, or Godot keeps stepping it against
        // a freed panel (use-after-free in the tween list).
        with_valid_overlay!(self.status_bar, |bar| {
            bar.bind_mut().stop_recording_animation();
        });
        remove_and_free(&mut self.status_bar);

        // ── 4. Clear cached UI state ────────────────────────────────────
        self.cache = DirtyCache::default();
    }

    /// Hard reset after the parent editor has been freed externally.
    ///
    /// The editor (parent node) is already gone, so Godot auto-freed all child
    /// overlay nodes. We drop the stale `Gd<T>` references here to avoid holding
    /// dangling instance IDs, and reset the dirty cache so the next `update()`
    /// after reattach repaints unconditionally.
    pub(crate) fn reset_cached_state(&mut self) {
        self.cache = DirtyCache::default();
        self.saved = SavedEditorState::default();
        self.native_caret = NativeCaretColor::default();
        self.soft_keyboard = SoftKeyboard::default();
        self.cursor_enabled = true;
        self.status_bar.take();
        self.cursor.take();
        self.line_numbers.take();
    }

    /// Refresh all overlays from the latest engine snapshot. Called once per
    /// keystroke.
    pub(crate) fn update(&mut self, snap: &UiSnapshot, editor: &mut Gd<CodeEdit>) {
        // Force re-shaping so character widths reflect any text changes.
        // Cost: ~4 FFI calls per keystroke (free + create + add_string +
        // tab_align on one line). Negligible.
        self.shaped_cache.invalidate();

        // ── 1. Status bar ────────────────────────────────────────────────
        // Always repaint while command line is active (every character typed
        // changes display). Otherwise dirty-check individual fields.
        let mode_changed = self.cache.last_mode != Some(snap.mode);
        let message_changed = self.cache.last_message != snap.message;
        let recording_changed = self.cache.last_recording != snap.recording_register;
        let pending_changed =
            self.cache.last_pending_keys.as_deref() != Some(snap.pending_keys.as_str());
        let cmdline_active = snap.cmdline.is_some();

        if mode_changed || message_changed || recording_changed || pending_changed || cmdline_active
        {
            with_valid_overlay!(self.status_bar, |bar| {
                bar.bind_mut().update(snap);
            });
            self.cache.last_mode = Some(snap.mode);
            self.cache.last_message = snap.message.clone();
            self.cache.last_recording = snap.recording_register;
            self.cache.last_pending_keys = Some(snap.pending_keys.clone());
        }

        // ── 2. Cursor ────────────────────────────────────────────────────
        self.cache.cached_visual_head = snap.visual_head;
        // Bind geometry before the overlay borrow so the borrow checker can
        // see self.shaped_cache and self.cursor as separate field borrows.
        let cursor_geom = compute_cursor_geometry(&mut self.shaped_cache, editor, snap.visual_head);
        if let Some(cursor) = valid_mut(&mut self.cursor) {
            let mut vim_cursor = cursor.bind_mut();
            // Always push mode even without geometry, so the shape doesn't
            // get stuck (e.g. beam lingering after insert-repeat exit).
            vim_cursor.set_style(snap.cursor_style, snap.mode);
            // visual_head: in visual mode, Godot's caret is at the exclusive
            // selection end, but Vim's cursor should render at the head.
            if let Some(geom) = cursor_geom {
                vim_cursor.set_target(&geom);
                drop(vim_cursor);
                cursor.set_visible(self.cursor_enabled);
            } else {
                drop(vim_cursor);
                cursor.set_visible(false);
            }
        }

        // ── 2b. Native caret for multi-cursor, transparent for single ───
        // Multi-cursor: restore native caret color so Godot renders secondary
        // cursors. VimCursor overlay covers the primary (acceptable overlap).
        // Single cursor: transparent (VimCursor handles rendering).
        self.native_caret
            .update(editor, snap.cursor_count, self.cursor_enabled);
        if snap.cursor_count > 1 {
            editor.set_caret_type(mode_to_native_caret(snap.mode));
        }

        // ── 2c. Native caret type (when custom cursor is disabled) ──────
        if !self.cursor_enabled {
            editor.set_caret_type(mode_to_native_caret(snap.mode));
        }

        // ── 2d. On-screen keyboard (Android) ─────────────────────────────
        self.soft_keyboard.update(editor, snap.mode);
    }

    /// Lightweight cursor-only refresh for scroll/draw signal handlers.
    /// Keeps the overlay in sync with the viewport between keystrokes.
    pub(crate) fn update_cursor_position(&mut self, editor: &Gd<CodeEdit>) {
        // Bind geometry before the overlay borrow so the borrow checker can
        // see self.shaped_cache and self.cursor as separate field borrows.
        let geom = compute_cursor_geometry(
            &mut self.shaped_cache,
            editor,
            self.cache.cached_visual_head,
        );
        if let Some(cursor) = valid_mut(&mut self.cursor) {
            if let Some(geom) = geom {
                cursor.bind_mut().set_target(&geom);
                cursor.set_visible(self.cursor_enabled);
            } else {
                cursor.set_visible(false);
            }
        }
    }

    /// Push user settings into all relevant overlays. Called on attach
    /// and whenever settings are reloaded at runtime.
    pub(crate) fn apply_settings(
        &mut self,
        snapshot: &crate::settings::SettingsSnapshot,
        current_mode: Mode,
        editor: &mut Gd<CodeEdit>,
    ) {
        with_valid_overlay!(self.cursor, |cursor| {
            let mut vim_cursor = cursor.bind_mut();
            vim_cursor.set_color_map(CursorColorMap {
                normal: snapshot.cursor.normal,
                insert: snapshot.cursor.insert,
                visual: snapshot.cursor.visual,
                command: snapshot.cursor.command,
            });
            // Force repaint now so color is correct before the next keystroke.
            vim_cursor.set_style(CursorStyle::for_mode(current_mode), current_mode);

            // Blink speed: derive from Godot's native caret_blink settings.
            let blink_speed = if editor.is_caret_blink_enabled() {
                let interval = editor.get_caret_blink_interval() as f64;
                if interval > 0.0 {
                    std::f64::consts::PI / interval
                } else {
                    0.0
                }
            } else {
                0.0
            };
            vim_cursor.set_animation(snapshot.cursor.lerp_speed, blink_speed);
            vim_cursor.set_dimensions(2.0, snapshot.cursor.underline_height as f32);
        });

        // ── Cursor enable/disable toggle ────────────────────────────────
        // Swaps between the custom VimCursor overlay and Godot's native caret.
        // The native caret was made transparent on attach; toggling requires
        // restoring/re-hiding the caret_color override.
        if snapshot.cursor.enabled != self.cursor_enabled {
            if !snapshot.cursor.enabled {
                with_valid_overlay!(self.cursor, |cursor| {
                    cursor.set_visible(false);
                });
                self.native_caret.set_vim_cursor(editor, false);
                editor.set_caret_type(mode_to_native_caret(current_mode));
            } else {
                self.native_caret.set_vim_cursor(editor, true);
                with_valid_overlay!(self.cursor, |cursor| {
                    cursor.set_visible(true);
                });
            }
            self.cursor_enabled = snapshot.cursor.enabled;
        }

        with_valid_overlay!(self.line_numbers, |ln| {
            ln.bind_mut().set_mode(snapshot.line_number_mode);
        });

        with_valid_overlay!(self.status_bar, |bar| {
            bar.bind_mut().apply_colors(&snapshot.status_bar);
        });
    }
}

impl Drop for UiCoordinator {
    fn drop(&mut self) {
        // Diagnostic only -- we can't queue_free() here because the parent
        // node may already be freed, making these Gd references dangling.
        if self.status_bar.is_some() || self.cursor.is_some() || self.line_numbers.is_some() {
            log::warn!(
                "UiCoordinator dropped with overlays still attached — detach() was not called"
            );
        }
    }
}

/// Take a node out of `slot`, detach from parent, and `queue_free()`.
/// Callers needing pre-teardown cleanup (e.g. stopping tweens) must do so
/// via `slot.as_mut()` before calling this.
fn remove_and_free<T: GodotClass + Inherits<Node>>(slot: &mut Option<Gd<T>>) {
    if let Some(node) = slot.take() {
        let mut gd_node = node.upcast::<Node>();
        if !gd_node.is_instance_valid() {
            return; // child auto-freed with the editor; just drop the dangling Gd
        }
        if let Some(mut parent) = gd_node.get_parent() {
            parent.remove_child(&gd_node);
        }
        gd_node.queue_free();
    }
}

/// Fallback when VimCursor is disabled: Insert -> line, everything else -> block.
fn mode_to_native_caret(mode: Mode) -> CaretType {
    match mode {
        Mode::Insert | Mode::Prompt => CaretType::LINE,
        Mode::Normal | Mode::Select => CaretType::BLOCK,
    }
}

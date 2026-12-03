//! Buffer navigation: `:bn`, `:bp`, `:b<N>` via Godot's ScriptEditor TabContainer.

use super::{HostRequestId, HostResult};
use godot::classes::{CodeEdit, EditorInterface, Node, TabContainer};
use godot::prelude::*;

use super::{host_failure, host_success};
use crate::scene_tree::{find_descendant, MAX_DISCOVERY_DEPTH};

/// Locate the ScriptEditor's TabContainer by walking the scene tree.
///
/// Godot does not expose the ScriptEditor's tab container directly through its
/// API, so we must discover it via `find_descendant`. Returns a `HostResult`
/// error if the script editor or tab container is unavailable (e.g., editor not
/// fully initialized).
fn get_tabs(id: HostRequestId) -> Result<Gd<TabContainer>, HostResult> {
    let script_editor = EditorInterface::singleton()
        .get_script_editor()
        .ok_or_else(|| host_failure(id, "E5: No script editor available"))?;
    find_descendant::<TabContainer>(&script_editor.upcast(), MAX_DISCOVERY_DEPTH)
        .ok_or_else(|| host_failure(id, "E5: No tab container found in script editor"))
}

/// Transfer keyboard focus to the newly-selected tab's CodeEdit.
///
/// Uses `call_deferred("grab_focus")` rather than immediate `grab_focus()` because
/// Godot processes tab switches asynchronously — the new tab's control may not be
/// fully ready for focus in the current frame. Falls back to focusing the tab's
/// root control if no CodeEdit is found (e.g., visual shader editors).
fn defer_focus_to_new_tab(tabs: &Gd<TabContainer>) {
    if let Some(control) = tabs.get_current_tab_control() {
        if let Some(edit) =
            find_descendant::<CodeEdit>(&control.clone().upcast(), MAX_DISCOVERY_DEPTH)
        {
            edit.upcast::<Node>().call_deferred("grab_focus", &[]);
        } else {
            control.upcast::<Node>().call_deferred("grab_focus", &[]);
        }
    }
}

/// `:bn` / `:bp` — switch to next or previous buffer.
///
/// Vim's buffer model maps to Godot's ScriptEditor tabs: each open script
/// corresponds to one tab. Unlike Vim, there is no concept of hidden buffers,
/// so going past the first or last tab is an error rather than wrapping.
pub(super) fn handle_switch_buffer(id: HostRequestId, delta: i32) -> HostResult {
    log::debug!("buffer::switch: count={}", delta);
    let mut tabs = match get_tabs(id) {
        Ok(t) => t,
        Err(e) => return e,
    };

    let count = tabs.get_tab_count();
    if count <= 1 {
        return host_failure(id, "Only one buffer open");
    }

    let current = tabs.get_current_tab();
    let target = current as i64 + delta as i64;
    if target >= count as i64 {
        return host_failure(id, "Cannot go beyond last buffer");
    }
    if target < 0 {
        return host_failure(id, "Cannot go before first buffer");
    }
    let next = i32::try_from(target).expect("bounds-checked above");
    tabs.set_current_tab(next);
    defer_focus_to_new_tab(&tabs);

    host_success(id)
}

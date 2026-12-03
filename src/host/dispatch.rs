//! Routes [`HostRequest`]s to the handler modules (file I/O, buffers, the
//! plugin's own commands) with security policy enforcement.

use godot::classes::{CodeEdit, EditorInterface, InputEventShortcut};
use godot::prelude::*;

use super::{host_failure, host_success, HostRequestId, HostResult};
use crate::plugin::PendingUiAction;
use crate::settings::{FileAccessScope, ShellExecution};
use crate::types::ForceOverride;

/// Something only Godot can do, asked for by a `:` command or a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HostRequest {
    WriteFile {
        path: Option<String>,
        force: bool,
    },
    WriteAll,
    Quit {
        force: bool,
    },
    WriteQuit {
        force: bool,
    },
    QuitAll {
        force: bool,
    },
    WriteQuitAll,
    EditFile {
        path: String,
        force: bool,
    },
    CloseBuffer {
        force: bool,
    },
    BufferNext {
        count: u32,
    },
    BufferPrev {
        count: u32,
    },
    GotoDefinition,
    ShowDocumentation,
    /// A Godot editor shortcut by path (`editor/quick_open`), or one of the
    /// plugin's registry actions by id (`godothelix.focus.left`).
    RunAction {
        name: String,
    },
    /// One of the plugin's own commands: `run`, `GodotBreakpoint`, `Scene`...
    Command(String),
    /// `:sh <command>`: run a shell command and show its output.
    Shell(String),
}

/// Security policy governing dangerous host operations.
///
/// Extracted from EditorSettings at call time and passed by value, keeping the
/// host layer decoupled from Godot's settings API. Each field gates a different
/// category of side effects.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SecurityPolicy {
    pub(crate) shell_execution: ShellExecution,
    pub(crate) file_access_scope: FileAccessScope,
}

/// Fulfil `request`. Registry actions are queued on `pending_ui_actions`,
/// since they need the plugin node.
pub(crate) fn execute(
    request: &HostRequest,
    editor: &mut Gd<CodeEdit>,
    policy: &SecurityPolicy,
    pending_ui_actions: &mut Vec<PendingUiAction>,
) -> HostResult {
    log::debug!("host::execute: {request:?}");
    let id = HostRequestId::new(1);
    match request {
        HostRequest::WriteFile { path, force } => {
            let mut host = super::GodotEditorHost(editor);
            super::file::handle_write_file(
                id,
                &mut host,
                path.as_deref(),
                ForceOverride::from(*force),
                policy.file_access_scope,
            )
        }
        HostRequest::Quit { force }
        | HostRequest::QuitAll { force }
        | HostRequest::CloseBuffer { force } => {
            let mut host = super::GodotEditorHost(editor);
            super::file::handle_quit(id, &mut host, ForceOverride::from(*force))
        }
        HostRequest::WriteQuit { force } => {
            let mut host = super::GodotEditorHost(editor);
            super::file::handle_write_quit(id, &mut host, ForceOverride::from(*force))
        }
        HostRequest::WriteQuitAll => {
            let mut host = super::GodotEditorHost(editor);
            super::file::handle_write_quit(id, &mut host, ForceOverride::Normal)
        }
        HostRequest::WriteAll => run_command(id, "saveall", editor),
        HostRequest::EditFile { path, force } => {
            let mut host = super::GodotEditorHost(editor);
            super::file::handle_edit_file(
                id,
                &mut host,
                path.as_str(),
                ForceOverride::from(*force),
                policy.file_access_scope,
            )
        }
        HostRequest::BufferNext { count } => {
            super::buffer::handle_switch_buffer(id, crate::bridge::codec::u32_to_i32_sat(*count))
        }
        HostRequest::BufferPrev { count } => {
            super::buffer::handle_switch_buffer(id, -crate::bridge::codec::u32_to_i32_sat(*count))
        }
        HostRequest::GotoDefinition => {
            let mut port = crate::bridge::port_impl::CodeEditPort(editor, pending_ui_actions);
            super::navigation::handle_goto_definition(&mut port);
            host_success(id)
        }
        HostRequest::ShowDocumentation => {
            let mut port = crate::bridge::port_impl::CodeEditPort(editor, pending_ui_actions);
            super::navigation::handle_show_documentation(&mut port);
            host_success(id)
        }
        HostRequest::Command(command) => run_command(id, command, editor),
        HostRequest::Shell(command) => {
            if !shell_allowed(policy) {
                return host_failure(id, SHELL_DISABLED);
            }
            super::external::handle_external_command(id, command)
        }
        HostRequest::RunAction { name } => {
            let request_id = id;
            let repeat = 1;
            // Link 0: the plugin's own action registry. Probed first so
            // `:action godothelix.fs.refresh` and `<Action>(godothelix.fs.create)`
            // reach the same ActionSpec a panel key would.
            //
            // The split is on the dot: action ids are dotted and slash-free
            // (`godothelix.fs.create`), Godot's editor-shortcut paths are
            // slash-bearing (`filesystem_dock/delete`). Anything dotted is
            // ours, so a shortcut path can never be shadowed.
            //
            // Execution hops to the plugin: an ActionSpec needs `&mut
            // GodotVimCore`, and this runs inside a `&mut controller` borrow.
            // The hop costs zero frames and runs after apply_ui_update and
            // set_input_as_handled; the plugin draws the UI again after it.
            if name.contains('.') && !name.contains('/') {
                pending_ui_actions.push(PendingUiAction::RunRegistryAction {
                    name: name.clone(),
                    count: repeat,
                });
                return host_success(request_id);
            }

            // Try editor shortcut synthesis first.
            let editor_iface = EditorInterface::singleton();
            let settings = editor_iface.get_editor_settings();
            if let Some(mut settings) = settings {
                if let Some(shortcut) =
                    crate::bridge::godot_calls::get_shortcut(&mut settings, name.as_str())
                {
                    let viewport = editor_iface
                        .get_base_control()
                        .and_then(|ctrl| ctrl.get_viewport());
                    if let Some(mut viewport) = viewport {
                        for _ in 0..repeat {
                            let mut event: Gd<InputEventShortcut> = InputEventShortcut::new_gd();
                            event.set_shortcut(&shortcut);
                            viewport.call_deferred(
                                "push_input",
                                &[event.to_variant(), false.to_variant()],
                            );
                        }
                        return host_success(request_id);
                    }
                    log::warn!("RunAction: shortcut found but no viewport for '{}'", name);
                }
            }

            // Fall back to custom command dispatch.
            let result =
                super::custom_commands::handle_custom_ex_command(request_id, name.as_str(), editor);
            // If the custom command handler returned success, use it.
            // Otherwise, report the action as unavailable.
            if matches!(result, HostResult::Failure { .. }) {
                host_failure(
                    request_id,
                    format!(
                        "Host action '{}' is not available in the Godot editor",
                        name
                    ),
                )
            } else {
                result
            }
        }
    }
}

fn run_command(id: HostRequestId, command: &str, editor: &mut Gd<CodeEdit>) -> HostResult {
    super::custom_commands::handle_custom_ex_command(id, command, editor)
}

/// Shown when a shell command is refused.
pub(crate) const SHELL_DISABLED: &str =
    "Shell commands are off: turn on Shell Execution in the plugin's Editor Settings";

/// Whether shell commands may run.
pub(crate) fn shell_allowed(policy: &SecurityPolicy) -> bool {
    policy.shell_execution != ShellExecution::Disabled
}

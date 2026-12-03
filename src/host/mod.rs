//! What Helix's `:` commands and pickers do in Godot: saving, quitting,
//! opening files, switching scripts, the plugin's own commands (`:run`,
//! the debugger), and running shell filters.

mod buffer;
mod custom_commands;
mod dispatch;
pub(crate) mod editor_host;
pub(crate) mod error;
mod external;
pub(crate) mod file;
mod navigation;

pub(crate) use dispatch::{execute, shell_allowed, HostRequest, SecurityPolicy, SHELL_DISABLED};
pub(crate) use editor_host::GodotEditorHost;

/// Tags a request in log lines and results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HostRequestId(u64);

impl HostRequestId {
    pub(crate) const fn new(id: u64) -> Self {
        Self(id)
    }
}

/// How a host request ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HostResult {
    Success {
        id: HostRequestId,
        message: Option<String>,
    },
    Failure {
        id: HostRequestId,
        error: String,
    },
    /// Text the request produced, such as a file's contents.
    Data {
        id: HostRequestId,
        data: String,
        offset: Option<usize>,
    },
    /// A shell filter's output.
    FilteredRange {
        id: HostRequestId,
        replacement: String,
        cursor_offset: Option<usize>,
        stderr: Option<String>,
        mark_dot_offset: Option<usize>,
    },
}

pub(crate) fn host_failure(id: HostRequestId, msg: impl Into<String>) -> HostResult {
    HostResult::Failure {
        id,
        error: msg.into(),
    }
}

pub(crate) fn host_success(id: HostRequestId) -> HostResult {
    HostResult::Success { id, message: None }
}

/// Run the shell `command` with `input` on its stdin: its output, and
/// whether it exited 0. Callers check the shell-execution policy first.
pub(crate) fn run_shell_filter(input: &str, command: &str) -> (String, bool) {
    match external::handle_filter(HostRequestId::new(0), input, command) {
        HostResult::FilteredRange {
            replacement,
            stderr,
            ..
        } => (replacement.to_string(), stderr.is_none()),
        HostResult::Failure { error, .. } => (error.to_string(), false),
        _ => (String::new(), false),
    }
}

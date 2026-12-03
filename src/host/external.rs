//! Shell execution and reindentation for `:!command`, `:{range}!command`, and
//! `={motion}`.
//!
//! Shell commands are executed via Godot's `Os::execute()` rather than Rust's
//! `std::process::Command` to ensure correct behavior in the Godot editor
//! process context (environment, working directory, platform detection).

use std::sync::atomic::{AtomicU32, Ordering};

use super::{HostRequestId, HostResult};
use godot::classes::Os;
use godot::prelude::*;

use super::host_failure;

static FILTER_COUNTER: AtomicU32 = AtomicU32::new(0);

struct TempFileGuard {
    path: std::path::PathBuf,
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Runtime OS detection via Godot rather than `cfg!(target_os)`, because Godot
/// plugins may be cross-compiled for a different target than the build host.
fn is_windows() -> bool {
    Os::singleton().get_name() == "Windows"
}

fn platform_shell() -> (&'static str, &'static str) {
    if is_windows() {
        ("cmd.exe", "/c")
    } else {
        ("/bin/sh", "-c")
    }
}

/// Execute a shell command and return (exit_code, captured_output).
///
/// `capture_stderr`: `true` merges stderr into stdout (for `:!cmd` display);
/// `false` discards stderr (for `:{range}!cmd` filters where stderr would
/// corrupt the replacement text).
fn run_shell_command(cmd: &str, capture_stderr: bool) -> (i32, String) {
    let (shell, flag) = platform_shell();
    log::debug!("shell: executing via {} {}: {}", shell, flag, cmd);
    let args = PackedStringArray::from(&[GString::from(flag), GString::from(cmd)]);
    let output_array = Array::<Variant>::new();

    let exit_code = Os::singleton()
        .execute_ex(&GString::from(shell), &args)
        .output(&output_array)
        .read_stderr(capture_stderr)
        .done();

    let output_text = output_array
        .get(0)
        .and_then(|v: Variant| v.try_to::<GString>().ok())
        .map(|s: GString| s.to_string())
        .unwrap_or_default();

    log::debug!(
        "shell: exit_code={} output_len={}",
        exit_code,
        output_text.len()
    );
    (exit_code, output_text)
}

/// Where the filter input goes. On Android `std::env::temp_dir()` can be
/// `/data/local/tmp`, which an app cannot write. The desktop keeps it, since
/// Godot's answer there ignores `$TMPDIR` on Linux and has forward slashes on
/// Windows, where the path goes into a `type` command.
fn temp_dir() -> std::path::PathBuf {
    if crate::platform::is_android() {
        let dir = Os::singleton().get_temp_dir().to_string();
        // `OS_Android::get_temp_path` answers "." when Java has no answer.
        if !dir.is_empty() && dir != "." {
            return std::path::PathBuf::from(dir);
        }
    }
    std::env::temp_dir()
}

/// Write filter input to a temp file for piping to the shell command.
///
/// Security: `create_new(true)` (O_EXCL) prevents symlink attacks — fails if
/// the path already exists. On Unix, permissions are restricted to 0o600.
/// The PID + atomic counter in the filename ensures uniqueness without races.
fn write_temp_input(text: &str) -> Option<String> {
    use std::io::Write;

    let path = temp_dir().join(format!(
        "godot_helix_filter_{}_{}.tmp",
        std::process::id(),
        FILTER_COUNTER.fetch_add(1, Ordering::Relaxed),
    ));

    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut file = opts
        .open(&path)
        .map_err(|e| {
            log::warn!("temp file creation failed: {e}");
            e
        })
        .ok()?;
    file.write_all(text.as_bytes())
        .map_err(|e| {
            log::warn!("Failed to write temp file {}: {}", path.display(), e);
            // Clean up the empty file we already created
            let _ = std::fs::remove_file(&path);
            e
        })
        .ok()?;

    Some(path.to_string_lossy().into_owned())
}

fn shell_escape_single_quotes(s: &str) -> String {
    s.replace('\'', "'\\''")
}

/// `:!command` — run a shell command, capturing both stdout and stderr.
pub(super) fn handle_external_command(id: HostRequestId, command: &str) -> HostResult {
    let (exit_code, output) = run_shell_command(command, true);

    if exit_code != 0 {
        log::warn!("External command exited with code {exit_code}: {command}");
    }

    HostResult::Data {
        id,
        data: output,
        offset: None,
    }
}

/// `:{range}!command` — pipe document text through an external filter.
///
/// Input is written to a temp file (avoiding shell escaping issues with
/// multi-line text) and piped via `cat`/`type` to the filter command. Stderr
/// is discarded so it cannot corrupt the replacement text.
pub(super) fn handle_filter(id: HostRequestId, input_text: &str, command: &str) -> HostResult {
    // `!{motion}` sends no command; Vim runs nothing then (ex_cmds.c, do_bang()).
    if command.trim().is_empty() {
        return host_failure(id, "No previous command");
    }
    let windows = is_windows();
    let temp_result = write_temp_input(input_text);
    let (exit_code, output) = match temp_result {
        Some(temp_path) => {
            let _guard = TempFileGuard {
                path: std::path::PathBuf::from(&temp_path),
            };
            let full_cmd = if windows {
                format!("type \"{temp_path}\" | {command}")
            } else {
                format!(
                    "cat '{}' | {command}",
                    shell_escape_single_quotes(&temp_path)
                )
            };
            run_shell_command(&full_cmd, false)
        }
        None => {
            return host_failure(id, "Cannot create temporary file for filter command");
        }
    };

    let stderr = if exit_code != 0 {
        log::warn!("Filter command exited with code {exit_code}: {command}");
        Some(format!("shell returned {exit_code}"))
    } else {
        None
    };

    HostResult::FilteredRange {
        id,
        replacement: output,
        cursor_offset: None,
        stderr,
        mark_dot_offset: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vim runs no shell for a filter with no command (ex_cmds.c, do_bang()
    /// and do_filter()); the range must be left as it is.
    #[test]
    fn empty_filter_command_runs_nothing() {
        for command in ["", " \t"] {
            let result = handle_filter(HostRequestId::new(1), "keep\n", command);
            match result {
                HostResult::Failure { error, .. } => {
                    assert_eq!(error.as_str(), "No previous command");
                }
                other => panic!("{command:?}: expected a failure, got {other:?}"),
            }
        }
    }

    #[test]
    fn no_single_quotes_unchanged() {
        assert_eq!(shell_escape_single_quotes("hello world"), "hello world");
    }

    #[test]
    fn empty_string_unchanged() {
        assert_eq!(shell_escape_single_quotes(""), "");
    }

    #[test]
    fn only_ascii_letters() {
        assert_eq!(shell_escape_single_quotes("abcXYZ"), "abcXYZ");
    }

    #[test]
    fn double_quotes_not_escaped() {
        assert_eq!(
            shell_escape_single_quotes(r#"hello "world""#),
            r#"hello "world""#
        );
    }

    #[test]
    fn backslashes_not_escaped() {
        assert_eq!(shell_escape_single_quotes(r"path\to\file"), r"path\to\file");
    }

    #[test]
    fn single_quote_at_start() {
        assert_eq!(
            shell_escape_single_quotes("'hello"),
            "'\\''".to_owned() + "hello"
        );
        assert_eq!(shell_escape_single_quotes("'hello"), "'\\''hello");
    }

    #[test]
    fn single_quote_at_end() {
        assert_eq!(shell_escape_single_quotes("hello'"), "hello'\\''");
    }

    #[test]
    fn single_quote_in_middle() {
        assert_eq!(shell_escape_single_quotes("it's"), "it'\\''s");
    }

    #[test]
    fn multiple_single_quotes() {
        assert_eq!(
            shell_escape_single_quotes("it's a 'test'"),
            "it'\\''s a '\\''test'\\''"
        );
    }

    #[test]
    fn consecutive_single_quotes() {
        assert_eq!(shell_escape_single_quotes("''"), "'\\'''\\''");
    }

    #[test]
    fn only_single_quote() {
        assert_eq!(shell_escape_single_quotes("'"), "'\\''");
    }

    #[test]
    fn multiline_no_quotes() {
        let input = "line one\nline two\nline three";
        assert_eq!(shell_escape_single_quotes(input), input);
    }

    #[test]
    fn multiline_with_quotes() {
        let input = "it's\na 'test'";
        let expected = "it'\\''s\na '\\''test'\\''";
        assert_eq!(shell_escape_single_quotes(input), expected);
    }

    #[test]
    fn unicode_without_quotes() {
        assert_eq!(shell_escape_single_quotes("日本語"), "日本語");
    }

    #[test]
    fn unicode_with_single_quote() {
        assert_eq!(shell_escape_single_quotes("日'語"), "日'\\''語");
    }

    #[test]
    fn dollar_sign_unchanged() {
        assert_eq!(shell_escape_single_quotes("$HOME"), "$HOME");
    }

    #[test]
    fn backticks_unchanged() {
        assert_eq!(shell_escape_single_quotes("`cmd`"), "`cmd`");
    }

    #[test]
    fn exclamation_mark_unchanged() {
        assert_eq!(shell_escape_single_quotes("hello!"), "hello!");
    }

    #[test]
    fn tabs_and_spaces_unchanged() {
        assert_eq!(shell_escape_single_quotes("a\tb  c"), "a\tb  c");
    }

    // ---------------------------------------------------------------
    // ---------------------------------------------------------------
}

//! Typed settings snapshot and configuration enums.
//!
//! [`SettingsSnapshot`] is an atomic, fully-validated view of all user settings
//! at a single point in time. It is constructed once per settings-change event
//! by [`super::reader::read_all`] and then pushed immutably to the engine and
//! UI layer. This snapshot-based design avoids partial reads where some fields
//! reflect pre-change values and others reflect post-change values.
//!
//! Configuration enums ([`LineNumberMode`], [`ShellExecution`], etc.) live here
//! rather than in the UI or engine because they describe user *preferences*
//! that flow from settings to consumers, not the reverse.

use crate::keys::KeyEvent;
use godot::prelude::*;

// ─────────────────────────────────────────────────────────────────────────────
// Security enums
// ─────────────────────────────────────────────────────────────────────────────

/// Controls whether `:!` and `:{range}!` shell execution is allowed.
/// Defaults to `Disabled` -- users must explicitly opt in via Editor Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShellExecution {
    #[default]
    Disabled,
    Enabled,
}

/// Controls which filesystem paths `:w`, `:r`, `:e` can access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FileAccessScope {
    /// Only `res://` and `user://` Godot virtual paths are allowed.
    #[default]
    ProjectOnly,
    Unrestricted,
}

/// Controls how `res://.godot-helix.toml` (project-level config) is treated.
///
/// A project-level config is a security concern because cloning a repo could
/// execute arbitrary shell commands. `Sandbox` strips `:!` from mappings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ProjectConfig {
    Disabled,
    /// Loads the config but drops remaps to `:` commands.
    #[default]
    Sandbox,
    Trusted,
}

// ─────────────────────────────────────────────────────────────────────────────
// LineNumberMode
// ─────────────────────────────────────────────────────────────────────────────

/// Display mode for line numbers in the gutter.
///
/// - `Absolute`: standard 1-based line numbers (like Vim `set number`).
/// - `Relative`: distance from the cursor line (like Vim `set relativenumber`).
/// - `Hybrid`: current line shows its absolute number, all others show relative
///   distance (like Vim `set number relativenumber`).
/// - `None`: no line numbers displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LineNumberMode {
    None,
    Absolute,
    Relative,
    #[default]
    Hybrid,
}

// ─────────────────────────────────────────────────────────────────────────────
// CursorSettings
// ─────────────────────────────────────────────────────────────────────────────

/// Cursor appearance and animation settings, grouped to keep
/// [`SettingsSnapshot`] from becoming a 30-field flat struct.
#[derive(Debug, Clone)]
pub(crate) struct CursorSettings {
    // ── Per-mode colors ─────────────────────────────────────────────────
    pub(crate) normal: Color,
    pub(crate) insert: Color,
    pub(crate) visual: Color,
    pub(crate) command: Color,

    // ── Dimensions / animation ──────────────────────────────────────────
    pub(crate) lerp_speed: f64,
    pub(crate) underline_height: f64,

    // ── Toggles ─────────────────────────────────────────────────────────
    pub(crate) enabled: bool,
}

// ─────────────────────────────────────────────────────────────────────────────
// StatusBarColors
// ─────────────────────────────────────────────────────────────────────────────

/// Status bar colors, one background per Vim mode plus shared foregrounds.
#[derive(Debug, Clone)]
pub(crate) struct StatusBarColors {
    pub(crate) normal_bg: Color,
    pub(crate) insert_bg: Color,
    pub(crate) visual_bg: Color,
    pub(crate) command_bg: Color,
    pub(crate) recording_bg: Color,
    pub(crate) text_fg: Color,
    pub(crate) error_fg: Color,
}

// ─────────────────────────────────────────────────────────────────────────────
// SettingsSnapshot
// ─────────────────────────────────────────────────────────────────────────────

/// Immutable, point-in-time view of all user settings.
///
/// Constructed atomically by [`reader::read_all`] on every settings-change
/// event, then pushed to the engine and UI. Fields are ordered by alignment
/// (8-byte, 4-byte, 1-byte) to minimize struct padding.
#[derive(Debug, Clone)]
pub(crate) struct SettingsSnapshot {
    // ── 8-byte aligned ──────────────────────────────────────────────────
    pub(crate) timeoutlen: i64,
    /// Pre-parsed from the comma-separated setting string so the input
    /// handler can do O(n) lookup without re-parsing on every keystroke.
    pub(crate) passthrough_keys: Vec<KeyEvent>,
    /// Empty means the usual places: `res://.godot-helix.toml`, then
    /// `user://godot-helix.toml`.
    pub(crate) config_file_path: String,

    // ── Composite structs ───────────────────────────────────────────────
    pub(crate) cursor: CursorSettings,
    pub(crate) status_bar: StatusBarColors,

    // ── 1-byte aligned (bool + small enums) ─────────────────────────────
    pub(crate) enabled: bool,
    /// `plugins/GodotHelix/input/back_as_escape`, read on Android only.
    pub(crate) back_as_escape: bool,
    pub(crate) log_level: crate::logging::LogLevel,
    pub(crate) line_number_mode: LineNumberMode,
    pub(crate) shell_execution: ShellExecution,
    pub(crate) file_access_scope: FileAccessScope,
    pub(crate) project_config: ProjectConfig,
}

#[cfg(test)]
impl SettingsSnapshot {
    /// Build a snapshot with parametrized numeric fields; everything else
    /// uses hardcoded defaults to isolate what each test is verifying.
    pub(crate) fn for_tests(timeoutlen: i64) -> Self {
        Self {
            log_level: crate::logging::LogLevel::Info,
            enabled: true,
            back_as_escape: true,
            line_number_mode: LineNumberMode::Hybrid,
            cursor: CursorSettings {
                normal: Color::WHITE,
                insert: Color::WHITE,
                visual: Color::WHITE,
                command: Color::WHITE,
                enabled: true,
                lerp_speed: 25.0,
                underline_height: 4.0,
            },
            status_bar: StatusBarColors {
                normal_bg: Color::from_rgb(0.5, 0.6, 0.8),
                insert_bg: Color::from_rgb(0.6, 0.8, 0.5),
                visual_bg: Color::from_rgb(0.8, 0.5, 0.5),
                command_bg: Color::from_rgb(0.157, 0.173, 0.204),
                recording_bg: Color::from_rgb(0.9, 0.2, 0.2),
                text_fg: Color::WHITE,
                error_fg: Color::from_rgb(1.0, 0.3, 0.3),
            },
            timeoutlen,
            passthrough_keys: Vec::new(),
            config_file_path: String::new(),
            shell_execution: ShellExecution::Disabled,
            file_access_scope: FileAccessScope::ProjectOnly,
            project_config: ProjectConfig::Sandbox,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_snapshot_defaults() {
        let snap = SettingsSnapshot::for_tests(1000);
        assert!(snap.enabled, "plugin should default to enabled (opt-out)");
        assert!(snap.cursor.enabled);
        assert_eq!(snap.cursor.lerp_speed, 25.0);
        assert_eq!(snap.cursor.underline_height, 4.0);
        assert_eq!(snap.project_config, ProjectConfig::Sandbox);
    }
}

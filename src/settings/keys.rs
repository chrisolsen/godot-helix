//! EditorSettings key path constants for all GodotHelix settings.
//!
//! The `plugins/GodotHelix/` prefix is a Godot convention: `EditorSettings` uses
//! the slash-separated path as a hierarchy, so these keys appear as a dedicated
//! collapsible section in Editor > Editor Settings. Values GodotVim saved under
//! `plugins/GodotVim/` are moved here once, at registration
//! (`registration::migrate_from_godotvim`).

// ─────────────────────────────────────────────────────────────────────────────
// Top-level
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const LOG_LEVEL: &str = "plugins/GodotHelix/log_level";

/// The revision the stored settings have been migrated to (see
/// `registration::SETTINGS_REVISION`). Not a user setting: the leading
/// underscore keeps it out of the inspector, and Godot always saves such
/// keys.
pub(crate) const SETTINGS_REVISION: &str = "_plugins/GodotHelix/settings_revision";
pub(crate) const ENABLED: &str = "plugins/GodotHelix/enabled";

// ─────────────────────────────────────────────────────────────────────────────
// Editor behavior
// ─────────────────────────────────────────────────────────────────────────────

// tabstop, shiftwidth, expandtab: not registered here — Godot's CodeEdit
// is the source of truth for indent settings. Synced in plugin/attach.rs.

pub(crate) const LINE_NUMBER_MODE: &str = "plugins/GodotHelix/editor/line_number_mode";

// ─────────────────────────────────────────────────────────────────────────────
// Cursor colors
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const CURSOR_NORMAL: &str = "plugins/GodotHelix/cursor/normal_mode_color";
pub(crate) const CURSOR_INSERT: &str = "plugins/GodotHelix/cursor/insert_mode_color";
pub(crate) const CURSOR_VISUAL: &str = "plugins/GodotHelix/cursor/visual_mode_color";
pub(crate) const CURSOR_COMMAND: &str = "plugins/GodotHelix/cursor/command_mode_color";

// ─────────────────────────────────────────────────────────────────────────────
// Cursor behavior
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const CURSOR_ENABLED: &str = "plugins/GodotHelix/cursor/enabled";

pub(crate) const CURSOR_LERP_SPEED: &str = "plugins/GodotHelix/cursor/lerp_speed";
pub(crate) const CURSOR_UNDERLINE_HEIGHT: &str = "plugins/GodotHelix/cursor/underline_height";

// ─────────────────────────────────────────────────────────────────────────────
// Key mapping
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const TIMEOUTLEN: &str = "plugins/GodotHelix/mapping/timeoutlen";
pub(crate) const CONFIG_FILE_PATH: &str = "plugins/GodotHelix/mapping/config_file_path";

// ─────────────────────────────────────────────────────────────────────────────
// Native Godot settings (read-only — NOT registered by GodotHelix)
// ─────────────────────────────────────────────────────────────────────────────

// ─────────────────────────────────────────────────────────────────────────────
// Input
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const PASSTHROUGH_KEYS: &str = "plugins/GodotHelix/input/passthrough_keys";
/// Android only: the Back key and gesture back act as Esc.
pub(crate) const BACK_AS_ESCAPE: &str = "plugins/GodotHelix/input/back_as_escape";

// ─────────────────────────────────────────────────────────────────────────────
// Security
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const SHELL_EXECUTION: &str = "plugins/GodotHelix/security/shell_execution";
pub(crate) const FILE_ACCESS_SCOPE: &str = "plugins/GodotHelix/security/file_access_scope";
pub(crate) const PROJECT_CONFIG: &str = "plugins/GodotHelix/security/project_config";

/// Keys only the user's own Editor Settings decide. A project's
/// `editor_overrides/` entry for one is ignored, so a committed project.godot
/// cannot loosen the project config policy, enable shell commands, widen file
/// access or name a config that is trusted at every tier.
pub(crate) const USER_ONLY: [&str; 4] = [
    PROJECT_CONFIG,
    SHELL_EXECUTION,
    FILE_ACCESS_SCOPE,
    CONFIG_FILE_PATH,
];

// ─────────────────────────────────────────────────────────────────────────────
// Status bar colors
// ─────────────────────────────────────────────────────────────────────────────

pub(crate) const STATUS_BAR_NORMAL_BG: &str = "plugins/GodotHelix/status_bar/normal_bg";
pub(crate) const STATUS_BAR_INSERT_BG: &str = "plugins/GodotHelix/status_bar/insert_bg";
pub(crate) const STATUS_BAR_VISUAL_BG: &str = "plugins/GodotHelix/status_bar/visual_bg";
pub(crate) const STATUS_BAR_COMMAND_BG: &str = "plugins/GodotHelix/status_bar/command_bg";
pub(crate) const STATUS_BAR_RECORDING_BG: &str = "plugins/GodotHelix/status_bar/recording_bg";
pub(crate) const STATUS_BAR_TEXT_FG: &str = "plugins/GodotHelix/status_bar/text_fg";
pub(crate) const STATUS_BAR_ERROR_FG: &str = "plugins/GodotHelix/status_bar/error_fg";

/// Every key this plugin stores, for moving GodotVim's values over.
pub(crate) const ALL: &[&str] = &[
    LOG_LEVEL,
    SETTINGS_REVISION,
    ENABLED,
    LINE_NUMBER_MODE,
    CURSOR_NORMAL,
    CURSOR_INSERT,
    CURSOR_VISUAL,
    CURSOR_COMMAND,
    CURSOR_ENABLED,
    CURSOR_LERP_SPEED,
    CURSOR_UNDERLINE_HEIGHT,
    TIMEOUTLEN,
    CONFIG_FILE_PATH,
    PASSTHROUGH_KEYS,
    BACK_AS_ESCAPE,
    SHELL_EXECUTION,
    FILE_ACCESS_SCOPE,
    PROJECT_CONFIG,
    STATUS_BAR_NORMAL_BG,
    STATUS_BAR_INSERT_BG,
    STATUS_BAR_VISUAL_BG,
    STATUS_BAR_COMMAND_BG,
    STATUS_BAR_RECORDING_BG,
    STATUS_BAR_TEXT_FG,
    STATUS_BAR_ERROR_FG,
];

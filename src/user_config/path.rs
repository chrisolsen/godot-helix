//! Config file path resolution.
//!
//! Resolves the active config file: the Config File Path setting, else the
//! project's own (`res://.godot-helix.toml`), else the user's
//! (`user://godot-helix.toml`).

use godot::classes::FileAccess;
use godot::prelude::*;

pub(crate) const PROJECT_PATH: &str = "res://.godot-helix.toml";
pub(crate) const USER_PATH: &str = "user://godot-helix.toml";

/// Resolved config path and provenance. `is_project_level` drives the
/// Project Config setting: project-level configs are sandboxed by default.
#[derive(Debug)]
pub(crate) struct ResolvedConfig {
    pub(crate) path: String,
    pub(crate) is_project_level: bool,
}

/// Resolve the active config file path.
///
/// Priority: the Config File Path setting, then the project's file, then the user's.
pub(crate) fn resolve(setting_override: &str) -> ResolvedConfig {
    if !setting_override.is_empty() {
        // User-configured override is treated as trusted (they chose the path).
        let resolved = ResolvedConfig {
            path: setting_override.to_string(),
            is_project_level: false,
        };
        log::debug!(
            "config::resolve: path='{}' is_project={}",
            resolved.path,
            resolved.is_project_level
        );
        return resolved;
    }

    if FileAccess::file_exists(&GString::from(PROJECT_PATH)) {
        let resolved = ResolvedConfig {
            path: PROJECT_PATH.to_string(),
            is_project_level: true,
        };
        log::debug!(
            "config::resolve: path='{}' is_project={}",
            resolved.path,
            resolved.is_project_level
        );
        return resolved;
    }

    let resolved = ResolvedConfig {
        path: USER_PATH.to_string(),
        is_project_level: false,
    };
    log::debug!(
        "config::resolve: path='{}' is_project={}",
        resolved.path,
        resolved.is_project_level
    );
    resolved
}

//! GodotHelix: Helix-style modal editing for Godot's script editor, as a
//! GDExtension.
//!
//! - [`helix`]: the editing engine. Modes, selections, the keymap and every
//!   command, with no Godot types.
//! - [`helix_controller`]: drives the engine from a `CodeEdit`, mirrors its
//!   edits and selections back, and turns its requests into Godot actions.
//! - [`user_config`]: the `config.toml` with key remaps and panel bindings.
//! - [`plugin`]: the [`GodotVimCore`] node: attaching to script tabs, signal
//!   wiring and input routing.
//! - [`bridge`]: Godot input parsing and the `CodeEdit` port.
//! - [`host`]: what `:` commands and pickers do in Godot (save, run, buffers).
//! - [`actions`] and [`navigation`]: keys for Godot's docks and panels,
//!   outside the script editor.
//! - [`ui`]: the status bar, the block cursor and the line numbers.
//! - [`settings`]: Editor Settings.
//!
//! # Keystroke data flow
//!
//! ```text
//! Godot InputEvent
//!   -> plugin::input -> bridge::input::parse_godot_key -> keys::KeyEvent
//!   -> helix_controller::process_cycle
//!        sync the engine from the CodeEdit (Godot's typing, clicks)
//!        helix::Engine::process_key -> effects
//!        helix_controller::mirror -> CodeEdit edits and carets
//!        host -> saves, pickers, LSP
//!   -> ui::coordinator::update(ui_snapshot)
//! ```

use godot::prelude::*;

mod actions;
mod bridge;
mod helix;
mod helix_controller;
mod host;
mod keys;
mod logging;
mod navigation;
mod platform;
mod plugin;
mod safety;
mod scene_tree;
mod settings;
mod types;
mod ui;
mod user_config;

#[cfg(test)]
mod testing;

struct GodotVimExt;

#[gdextension]
// SAFETY: The gdext `#[gdextension]` macro requires an unsafe impl to register
// this crate as a GDExtension library. The safety contract holds because:
//   1. All Godot callbacks run on the main thread (no Send/Sync issues).
//   2. All `Gd<T>` references are scoped to their callback lifetimes.
//   3. Rust panics are caught by `safety::panic_guard` at every signal handler
//      boundary, preventing unwinding across the FFI.
unsafe impl ExtensionLibrary for GodotVimExt {
    fn on_stage_init(stage: InitStage) {
        // Scene is the earliest stage where Godot's print macros work;
        // calling godot_print! at Servers or Core stage panics.
        if stage == InitStage::Scene {
            logging::init();
        }
    }
}

#[cfg(test)]
mod tests {
    /// gdext refuses to start on a Godot older than the API it was compiled
    /// against (`godot-ffi/src/interface_init.rs`, whole version triple), so
    /// that API must be exactly the oldest Godot the manifest admits.
    #[test]
    fn godot_api_matches_compatibility_minimum() {
        let manifest = include_str!("../addons/godot_helix/godot_helix.gdextension");
        let minimum = manifest
            .lines()
            .find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == "compatibility_minimum").then(|| value.trim().trim_matches('"'))
            })
            .expect("compatibility_minimum missing from godot_helix.gdextension");
        // Godot reads up to three dot-separated parts; a missing part is 0.
        let mut parts = minimum.split('.').map(|p| {
            p.parse::<u8>()
                .expect("compatibility_minimum is not a version")
        });
        let mut next = || parts.next().unwrap_or(0);
        let minimum = (next(), next(), next());

        assert_eq!(
            godot::init::GdextBuild::godot_static_version_triple(),
            minimum,
            "godot is built against a different API than compatibility_minimum; \
             set the matching api-4-N feature on the godot dependency"
        );
    }

    fn rust_sources() -> Vec<(std::path::PathBuf, String)> {
        fn visit(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).expect("read src") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    visit(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let src = std::fs::read_to_string(&path).expect("read file");
                    out.push((path, src));
                }
            }
        }
        let mut out = Vec::new();
        visit(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut out,
        );
        out
    }

    /// gdext 0.6 makes a non-tool class an inert placeholder in the editor,
    /// where every class of this plugin runs.
    #[test]
    fn every_godot_class_is_a_tool_class() {
        let mut missing = Vec::new();
        for (path, src) in rust_sources() {
            let mut lines = src.lines().enumerate();
            while let Some((i, line)) = lines.next() {
                if line.trim() == "#[derive(GodotClass)]" {
                    let class = lines.next().map_or("", |(_, l)| l.trim());
                    if !class.starts_with("#[class(tool") {
                        missing.push(format!("{}:{}", path.display(), i + 1));
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "add `tool` to these #[class(...)] attributes: {missing:?}"
        );
    }

    /// Godot binds `end_action` to `end_complex_operation` (text_edit.cpp
    /// `_bind_methods`), so a call closes whatever complex operation is open.
    #[test]
    fn no_end_action_in_src() {
        let needle = ["end", "_action("].concat();
        let users: Vec<String> = rust_sources()
            .into_iter()
            .filter(|(_, src)| src.contains(&needle))
            .map(|(path, _)| path.display().to_string())
            .collect();
        assert!(users.is_empty(), "{needle} in {users:?}");
    }

    /// `godot::sys` is gdext's private API and is renamed without notice.
    #[test]
    fn godot_sys_is_used_only_by_safety_engine_loaded() {
        let needle = ["godot", "::sys::"].concat();
        let users: Vec<String> = rust_sources()
            .into_iter()
            .filter(|(path, src)| src.contains(&needle) && !path.ends_with("src/safety.rs"))
            .map(|(path, _)| path.display().to_string())
            .collect();
        assert!(
            users.is_empty(),
            "call crate::safety::engine_loaded() instead: {users:?}"
        );
    }
}

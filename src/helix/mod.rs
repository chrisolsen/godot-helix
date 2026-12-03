//! A Helix-style modal editing engine.
//!
//! Self-contained: no Godot types. The plugin feeds it keys and mirrors the
//! edits and selections it produces into Godot's `CodeEdit`.

// Not wired into the plugin yet; the controller switches over in phase 2.
#![allow(dead_code)]

mod changes;
mod commands;
mod engine;
mod key;
pub(crate) mod keymap;
mod movement;
mod ops;
mod selection;
mod text;
mod textobject;

#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub(crate) use changes::{Change, ChangeSet};
#[allow(unused_imports)]
pub(crate) use engine::{
    DocState, Effect, Engine, HostAction, MessageKind, Mode, Options, Prompt, PromptKind,
    ShellKind, ShellOutput, ShellRequest, ViewAction, Viewport, WindowAction,
};
#[cfg(test)]
pub(crate) use key::parse_keys;
#[allow(unused_imports)]
pub(crate) use key::{KeyCode, KeyEvent};
#[allow(unused_imports)]
pub(crate) use selection::{Range, Selection};
#[allow(unused_imports)]
pub(crate) use text::Text;

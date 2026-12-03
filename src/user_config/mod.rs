//! The user's `config.toml`: key remaps for the editor, in Helix's format,
//! and bindings for Godot's docks and panels.
//!
//! ```toml
//! [keys.normal]
//! "C-s" = ":w"                                  # a `:` command
//! "A-x" = ["extend_line_below", "delete_selection"]   # a sequence
//! g = { a = "goto_last_accessed_file" }         # into the `g` menu
//!
//! [keys.insert]
//! j = { k = "normal_mode" }                     # `jk` leaves Insert mode
//!
//! [panel."dock.filesystem"]
//! a = "godothelix.fs.create"
//! "C-r" = { action = "godothelix.fs.rename", flags = ["norepeat"] }
//! d = false                                     # remove a default binding
//! ```
//!
//! The file is found by [`path::resolve`]. A project's own file (`res://`)
//! is loaded according to the Project Config setting: in Sandbox mode its
//! remaps to `:` commands and its `[panel]` bindings are dropped, since
//! those can run the game, the plugin's other commands, or dock actions
//! such as deleting files.

pub(crate) mod path;

use godot::classes::file_access::ModeFlags;
use godot::classes::FileAccess;
use godot::prelude::*;

use crate::helix::keymap::{parse_path, Command, KeyNode, KeyTrie, Keymaps};
use crate::helix::Mode;

/// The example config, written by `:config-new`.
pub(crate) const EXAMPLE: &str = include_str!("../../.godot-helix.toml.example");

/// What a config file gave.
#[derive(Debug, Default)]
pub(crate) struct UserConfig {
    pub(crate) keymaps: Keymaps,
    /// Panel bindings, as `panelmap` lines with the entry number they came from.
    pub(crate) panel_lines: Vec<(u32, String)>,
}

/// Problems found while loading, one line each.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct LoadReport {
    pub(crate) lines: Vec<String>,
}

impl LoadReport {
    pub(crate) fn has_problems(&self) -> bool {
        !self.lines.is_empty()
    }

    fn push(&mut self, line: String) {
        self.lines.push(line);
    }
}

/// Parse a config. `sandboxed` drops remaps to `:` commands. Bad entries
/// are skipped and reported; the rest of the file still loads.
pub(crate) fn parse(text: &str, sandboxed: bool) -> (UserConfig, LoadReport) {
    let mut config = UserConfig::default();
    let mut report = LoadReport::default();
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(e) => {
            report.push(format!("not valid TOML: {e}"));
            return (config, report);
        }
    };
    for (section, value) in table {
        match (section.as_str(), value) {
            ("keys", toml::Value::Table(modes)) => {
                for (mode_name, value) in modes {
                    let mode = match mode_name.as_str() {
                        "normal" => Mode::Normal,
                        "select" => Mode::Select,
                        "insert" => Mode::Insert,
                        other => {
                            report.push(format!(
                                "[keys.{other}]: no such mode (normal, select, insert)"
                            ));
                            continue;
                        }
                    };
                    let toml::Value::Table(bindings) = value else {
                        report.push(format!("[keys.{mode_name}] must be a table"));
                        continue;
                    };
                    let node = parse_node(
                        &bindings,
                        &format!("keys.{mode_name}"),
                        sandboxed,
                        &mut report,
                    );
                    config.keymaps.for_mode_mut(mode).merge(node);
                }
            }
            ("panel", toml::Value::Table(_)) if sandboxed => report.push(
                "[panel] skipped: this project's config is sandboxed (Project Config setting)"
                    .to_owned(),
            ),
            ("panel", toml::Value::Table(surfaces)) => {
                let mut entry = 0;
                for (surface, value) in surfaces {
                    let toml::Value::Table(bindings) = value else {
                        report.push(format!("[panel.{surface}] must be a table"));
                        continue;
                    };
                    for (keys, value) in bindings {
                        entry += 1;
                        match panel_line(&surface, &keys, &value) {
                            Ok(line) => config.panel_lines.push((entry, line)),
                            Err(e) => report.push(format!("[panel.{surface}] {keys}: {e}")),
                        }
                    }
                }
            }
            (other, _) => report.push(format!("unknown section `{other}` (keys, panel)")),
        }
    }
    (config, report)
}

fn parse_node(table: &toml::Table, at: &str, sandboxed: bool, report: &mut LoadReport) -> KeyNode {
    let mut node = KeyNode::default();
    for (keys, value) in table {
        let path = match parse_path(keys) {
            Ok(path) if !path.is_empty() => path,
            Ok(_) => {
                report.push(format!("[{at}]: empty key"));
                continue;
            }
            Err(e) => {
                report.push(format!("[{at}] {keys}: {e}"));
                continue;
            }
        };
        let trie = match value {
            toml::Value::Table(child) => KeyTrie::Node(parse_node(
                child,
                &format!("{at}.{keys}"),
                sandboxed,
                report,
            )),
            toml::Value::String(command) => match commands(&[command.as_str()], sandboxed) {
                Ok(commands) => KeyTrie::Leaf(commands),
                Err(e) => {
                    report.push(format!("[{at}] {keys}: {e}"));
                    continue;
                }
            },
            toml::Value::Array(items) => {
                let names: Option<Vec<&str>> = items.iter().map(toml::Value::as_str).collect();
                let Some(names) = names.filter(|n| !n.is_empty()) else {
                    report.push(format!(
                        "[{at}] {keys}: a sequence is a list of command names"
                    ));
                    continue;
                };
                match commands(&names, sandboxed) {
                    Ok(commands) => KeyTrie::Leaf(commands),
                    Err(e) => {
                        report.push(format!("[{at}] {keys}: {e}"));
                        continue;
                    }
                }
            }
            _ => {
                report.push(format!(
                    "[{at}] {keys}: expected a command, a list or a table"
                ));
                continue;
            }
        };
        node.bind(&path, trie);
    }
    node
}

fn commands(names: &[&str], sandboxed: bool) -> Result<Vec<Command>, String> {
    names
        .iter()
        .map(|name| {
            let command = Command::parse(name)?;
            if sandboxed && matches!(command, Command::Typable(_)) {
                return Err(format!(
                    "`{name}` skipped: this project's config is sandboxed (Project Config setting)"
                ));
            }
            Ok(command)
        })
        .collect()
}

/// One `[panel.<surface>]` entry as a `panelmap` or `panelunmap` line.
fn panel_line(surface: &str, keys: &str, value: &toml::Value) -> Result<String, String> {
    let lhs: String = parse_path(keys)?
        .into_iter()
        .map(|key| {
            crate::helix_controller::from_helix_key(key)
                .to_notation()
                .into_owned()
        })
        .collect();
    if lhs.is_empty() {
        return Err("empty key".to_owned());
    }
    let (action, flags, params) = match value {
        toml::Value::Boolean(false) => return Ok(format!("panelunmap {surface} {lhs}")),
        toml::Value::String(action) => (action.as_str(), Vec::new(), Vec::new()),
        toml::Value::Table(t) => {
            let action = t
                .get("action")
                .and_then(toml::Value::as_str)
                .ok_or("a table needs `action = \"...\"`")?;
            let mut flags = Vec::new();
            if let Some(list) = t.get("flags") {
                for flag in list.as_array().ok_or("`flags` is a list")? {
                    let flag = flag.as_str().ok_or("`flags` is a list of names")?;
                    flags.push(format!("<{flag}>"));
                }
            }
            let mut params = Vec::new();
            if let Some(table) = t.get("params") {
                for (k, v) in table.as_table().ok_or("`params` is a table")? {
                    let v = match v {
                        toml::Value::String(s) => s.clone(),
                        toml::Value::Integer(i) => i.to_string(),
                        toml::Value::Float(f) => f.to_string(),
                        toml::Value::Boolean(b) => b.to_string(),
                        _ => return Err(format!("param `{k}` must be a string, number or bool")),
                    };
                    params.push(format!("{k}={v}"));
                }
            }
            for key in t.keys() {
                if !matches!(key.as_str(), "action" | "flags" | "params") {
                    return Err(format!("unknown field `{key}` (action, flags, params)"));
                }
            }
            (action, flags, params)
        }
        _ => return Err("expected an action id, a table, or false to remove".to_owned()),
    };
    let mut line = String::from("panelmap ");
    for flag in &flags {
        line.push_str(flag);
        line.push(' ');
    }
    line.push_str(&format!("{surface} {lhs} {action}"));
    for param in &params {
        line.push(' ');
        line.push_str(param);
    }
    Ok(line)
}

/// Read a file through Godot, so `res://` and `user://` paths work.
pub(crate) fn read_file(path: &str) -> Option<String> {
    let gd_path = GString::from(path);
    if !FileAccess::file_exists(&gd_path) {
        return None;
    }
    let file = FileAccess::open(&gd_path, ModeFlags::READ)?;
    Some(file.get_as_text().to_string())
}

pub(crate) fn write_file(path: &str, content: &str) -> Result<(), String> {
    let Some(mut file) = FileAccess::open(&GString::from(path), ModeFlags::WRITE) else {
        return Err(format!("cannot write {path}"));
    };
    file.store_string(&GString::from(content));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helix::keymap::parse_path;

    fn leaf(config: &UserConfig, mode: Mode, path: &str) -> Option<KeyTrie> {
        config
            .keymaps
            .for_mode(mode)
            .get(&parse_path(path).unwrap())
            .cloned()
    }

    #[test]
    fn keys_sections_merge_into_the_defaults() {
        let (config, report) = parse(
            r#"
[keys.normal]
"C-s" = ":w"
"A-x" = ["extend_line_below", "delete_selection"]
g = { a = "goto_last_accessed_file", q = ":wq" }

[keys.insert]
j = { k = "normal_mode" }
"#,
            false,
        );
        assert_eq!(report, LoadReport::default());
        assert_eq!(
            leaf(&config, Mode::Normal, "C-s"),
            Some(KeyTrie::Leaf(vec![Command::Typable("w".into())]))
        );
        assert!(
            matches!(leaf(&config, Mode::Normal, "A-x"), Some(KeyTrie::Leaf(c)) if c.len() == 2)
        );
        assert!(leaf(&config, Mode::Normal, "g q").is_some());
        assert!(
            leaf(&config, Mode::Normal, "g e").is_some(),
            "the rest of `g` stays"
        );
        assert!(leaf(&config, Mode::Insert, "j k").is_some());
    }

    #[test]
    fn bad_entries_are_reported_and_skipped() {
        let (config, report) = parse(
            r#"
[keys.normal]
w = "fly"
"S-x" = "yank"
e = 3
b = "move_prev_word_start"

[keys.visual]
x = "yank"

[nope]
"#,
            false,
        );
        assert_eq!(report.lines.len(), 5, "{report:?}");
        assert!(leaf(&config, Mode::Normal, "b").is_some());
        assert!(parse("not toml = = 1", false).1.has_problems());
    }

    #[test]
    fn sandbox_drops_typable_commands() {
        let (config, report) = parse("[keys.normal]\nq = \":run\"\nw = \"yank\"\n", true);
        assert_eq!(report.lines.len(), 1);
        assert!(report.lines[0].contains("sandboxed"));
        assert_eq!(
            leaf(&config, Mode::Normal, "w"),
            Some(KeyTrie::Leaf(vec![Command::Named("yank")]))
        );
    }

    #[test]
    fn sandbox_drops_panel_bindings() {
        let (config, report) = parse("[panel.dock]\nd = \"godothelix.fs.delete\"\n", true);
        assert!(config.panel_lines.is_empty());
        assert_eq!(report.lines.len(), 1);
    }

    #[test]
    fn panel_tables_become_panelmap_lines() {
        let (config, report) = parse(
            r#"
[panel."dock.filesystem"]
a = "godothelix.fs.create"
"C-r" = { action = "godothelix.fs.rename", flags = ["norepeat"], params = { count = 2 } }
"g g" = "godothelix.item.first"
d = false
"#,
            false,
        );
        assert_eq!(report, LoadReport::default());
        let lines: Vec<&str> = config.panel_lines.iter().map(|(_, l)| l.as_str()).collect();
        assert!(lines.contains(&"panelmap dock.filesystem a godothelix.fs.create"));
        assert!(lines
            .contains(&"panelmap <norepeat> dock.filesystem <C-r> godothelix.fs.rename count=2"));
        assert!(lines.contains(&"panelmap dock.filesystem gg godothelix.item.first"));
        assert!(lines.contains(&"panelunmap dock.filesystem d"));
    }

    #[test]
    fn the_shipped_example_loads_cleanly_with_every_example_on() {
        assert_eq!(parse(EXAMPLE, false).1, LoadReport::default());
        // Prose comments start with `##`; example lines with a single `#`.
        let enabled: String = EXAMPLE
            .lines()
            .map(|l| {
                if l.starts_with("##") {
                    ""
                } else {
                    l.strip_prefix("# ").unwrap_or(l)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let (config, report) = parse(&enabled, false);
        assert_eq!(report, LoadReport::default(), "{enabled}");
        assert!(leaf(&config, Mode::Insert, "j k").is_some());
        assert_eq!(config.panel_lines.len(), 3);
    }
}

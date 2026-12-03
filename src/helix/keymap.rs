//! Keymaps: which keys run which commands, per mode, as a tree of key
//! nodes like Helix's. `g`, `m`, `z`, `Space` and the rest are nodes whose
//! children are the minor mode's keys. A `config.toml` merges into the
//! defaults with [`KeyNode::merge`].

use std::collections::HashMap;

use super::engine::Mode;
use super::key::{parse_key, KeyEvent};

/// What a key runs: a command by name, or a `:` command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Named(&'static str),
    Typable(String),
}

impl Command {
    /// `"move_char_left"`, or `":w"` for a command line.
    pub(crate) fn parse(s: &str) -> Result<Self, String> {
        if let Some(line) = s.strip_prefix(':') {
            return Ok(Self::Typable(line.trim().to_owned()));
        }
        COMMANDS
            .iter()
            .find(|c| **c == s)
            .map(|c| Self::Named(c))
            .ok_or_else(|| format!("unknown command `{s}`"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum KeyTrie {
    /// One or more commands, run in order.
    Leaf(Vec<Command>),
    Node(KeyNode),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KeyNode {
    /// Shown in the status bar while the node waits for its next key.
    pub(crate) label: String,
    /// A sticky node (`Z`) stays open after each command until Esc.
    pub(crate) sticky: bool,
    pub(crate) map: HashMap<KeyEvent, KeyTrie>,
}

impl KeyNode {
    pub(crate) fn new(label: &str) -> Self {
        Self {
            label: label.to_owned(),
            ..Self::default()
        }
    }

    /// The trie at `path` below this node.
    pub(crate) fn get(&self, path: &[KeyEvent]) -> Option<&KeyTrie> {
        let (first, rest) = path.split_first()?;
        let trie = self.map.get(first)?;
        if rest.is_empty() {
            return Some(trie);
        }
        match trie {
            KeyTrie::Node(node) => node.get(rest),
            KeyTrie::Leaf(_) => None,
        }
    }

    /// The node at `path`, or `self` for an empty path.
    pub(crate) fn node(&self, path: &[KeyEvent]) -> Option<&Self> {
        if path.is_empty() {
            return Some(self);
        }
        match self.get(path)? {
            KeyTrie::Node(node) => Some(node),
            KeyTrie::Leaf(_) => None,
        }
    }

    pub(crate) fn bind(&mut self, path: &[KeyEvent], trie: KeyTrie) {
        let Some((first, rest)) = path.split_first() else {
            return;
        };
        if rest.is_empty() {
            self.map.insert(*first, trie);
            return;
        }
        let child = self
            .map
            .entry(*first)
            .or_insert_with(|| KeyTrie::Node(KeyNode::default()));
        if let KeyTrie::Leaf(_) = child {
            *child = KeyTrie::Node(KeyNode::default());
        }
        if let KeyTrie::Node(node) = child {
            node.bind(rest, trie);
        }
    }

    fn set_node(&mut self, path: &[KeyEvent], label: &str, sticky: bool) {
        let Some((first, rest)) = path.split_first() else {
            self.label = label.to_owned();
            self.sticky = sticky;
            return;
        };
        let child = self
            .map
            .entry(*first)
            .or_insert_with(|| KeyTrie::Node(KeyNode::default()));
        if let KeyTrie::Node(node) = child {
            node.set_node(rest, label, sticky);
        }
    }

    /// Lay `other` over this node: its keys replace ours, and nodes merge
    /// key by key, so a config can add `g a` without losing the rest of `g`.
    pub(crate) fn merge(&mut self, other: Self) {
        if !other.label.is_empty() {
            self.label = other.label;
        }
        self.sticky |= other.sticky;
        for (key, trie) in other.map {
            match (self.map.get_mut(&key), trie) {
                (Some(KeyTrie::Node(ours)), KeyTrie::Node(theirs)) => ours.merge(theirs),
                (_, trie) => {
                    self.map.insert(key, trie);
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Keymaps {
    pub(crate) normal: KeyNode,
    pub(crate) select: KeyNode,
    pub(crate) insert: KeyNode,
}

impl Default for Keymaps {
    fn default() -> Self {
        let normal = build(NORMAL, NORMAL_NODES);
        let mut select = normal.clone();
        rename_for_select(&mut select);
        for (path, command) in SELECT_EXTRA {
            bind_str(&mut select, path, command);
        }
        let insert = build(INSERT, &[]);
        Self {
            normal,
            select,
            insert,
        }
    }
}

impl Keymaps {
    pub(crate) fn for_mode(&self, mode: Mode) -> &KeyNode {
        match mode {
            Mode::Normal => &self.normal,
            Mode::Select => &self.select,
            Mode::Insert => &self.insert,
        }
    }

    pub(crate) fn for_mode_mut(&mut self, mode: Mode) -> &mut KeyNode {
        match mode {
            Mode::Normal => &mut self.normal,
            Mode::Select => &mut self.select,
            Mode::Insert => &mut self.insert,
        }
    }
}

/// Commands that wait for a following char, such as `f` and `r`.
const AWAITS_CHAR: &[&str] = &[
    "find_till_char",
    "find_next_char",
    "till_prev_char",
    "find_prev_char",
    "extend_till_char",
    "extend_next_char",
    "extend_till_prev_char",
    "extend_prev_char",
    "replace",
    "select_register",
    "surround_add",
    "surround_replace",
    "surround_delete",
    "select_textobject_around",
    "select_textobject_inner",
];

/// Whether `key`, pressed in Normal or Select mode with the default
/// keymaps, leaves the engine waiting for another key: it opens a node
/// (`g`, `space`, `C-w`), starts a count, or runs a command that takes a
/// char (`f`, `r`). Something that consumes such a key before the engine
/// sees it would strand the key after it.
pub(crate) fn starts_sequence(key: KeyEvent) -> bool {
    static DEFAULTS: std::sync::OnceLock<Keymaps> = std::sync::OnceLock::new();
    if key
        .plain_char()
        .is_some_and(|c| c.is_ascii_digit() && c != '0')
    {
        return true;
    }
    let maps = DEFAULTS.get_or_init(Keymaps::default);
    [&maps.normal, &maps.select]
        .iter()
        .any(|root| match root.get(&[key]) {
            Some(KeyTrie::Node(_)) => true,
            Some(KeyTrie::Leaf(commands)) => commands
                .iter()
                .any(|c| matches!(c, Command::Named(name) if AWAITS_CHAR.contains(name))),
            None => false,
        })
}

/// Parse `"g g"`, `"space w h"`: key names separated by spaces.
pub(crate) fn parse_path(path: &str) -> Result<Vec<KeyEvent>, String> {
    path.split(' ')
        .filter(|s| !s.is_empty())
        .map(parse_key)
        .collect()
}

fn bind_str(node: &mut KeyNode, path: &str, command: &str) {
    let keys = parse_path(path).unwrap_or_else(|e| panic!("default keymap: {e}"));
    let command = Command::parse(command).unwrap_or_else(|e| panic!("default keymap: {e}"));
    node.bind(&keys, KeyTrie::Leaf(vec![command]));
}

fn build(bindings: &[(&str, &str)], nodes: &[(&str, &str, bool)]) -> KeyNode {
    let mut root = KeyNode::new("");
    for (path, command) in bindings {
        bind_str(&mut root, path, command);
    }
    for (path, label, sticky) in nodes {
        let keys = parse_path(path).unwrap_or_else(|e| panic!("default keymap: {e}"));
        root.set_node(&keys, label, *sticky);
    }
    root
}

/// Select mode's keymap is Normal's with its motions extending, as Helix's is.
fn rename_for_select(node: &mut KeyNode) {
    for trie in node.map.values_mut() {
        match trie {
            KeyTrie::Node(child) => rename_for_select(child),
            KeyTrie::Leaf(commands) => {
                for command in commands {
                    if let Command::Named(name) = command {
                        if let Some((_, to)) = SELECT_RENAMES.iter().find(|(from, _)| from == name)
                        {
                            *command = Command::Named(to);
                        }
                    }
                }
            }
        }
    }
}

/// Every command a keymap can name.
pub(crate) const COMMANDS: &[&str] = &[
    // Movement
    "no_op",
    "move_char_left",
    "move_char_right",
    "move_visual_line_down",
    "move_visual_line_up",
    "move_line_down",
    "move_line_up",
    "move_next_word_start",
    "move_prev_word_start",
    "move_next_word_end",
    "move_next_long_word_start",
    "move_prev_long_word_start",
    "move_next_long_word_end",
    "find_till_char",
    "find_next_char",
    "till_prev_char",
    "find_prev_char",
    "goto_line",
    "repeat_last_motion",
    "goto_line_start",
    "goto_line_end",
    "goto_line_end_newline",
    "goto_first_nonwhitespace",
    "page_up",
    "page_down",
    "page_cursor_half_up",
    "page_cursor_half_down",
    "jump_forward",
    "jump_backward",
    "save_selection",
    "extend_char_left",
    "extend_char_right",
    "extend_visual_line_down",
    "extend_visual_line_up",
    "extend_line_down",
    "extend_line_up",
    "extend_next_word_start",
    "extend_prev_word_start",
    "extend_next_word_end",
    "extend_next_long_word_start",
    "extend_prev_long_word_start",
    "extend_next_long_word_end",
    "extend_till_char",
    "extend_next_char",
    "extend_till_prev_char",
    "extend_prev_char",
    "extend_to_line_start",
    "extend_to_line_end",
    "extend_to_first_nonwhitespace",
    "extend_to_file_start",
    "extend_to_last_line",
    "extend_to_line",
    "extend_to_column",
    // Changes
    "replace",
    "replace_with_yanked",
    "switch_case",
    "switch_to_lowercase",
    "switch_to_uppercase",
    "insert_mode",
    "append_mode",
    "insert_at_line_start",
    "insert_at_line_end",
    "open_below",
    "open_above",
    "repeat_last_insert",
    "undo",
    "redo",
    "earlier",
    "later",
    "yank",
    "paste_after",
    "paste_before",
    "select_register",
    "indent",
    "unindent",
    "format_selections",
    "delete_selection",
    "delete_selection_noyank",
    "change_selection",
    "change_selection_noyank",
    "increment",
    "decrement",
    "record_macro",
    "replay_macro",
    "shell_pipe",
    "shell_pipe_to",
    "shell_insert_output",
    "shell_append_output",
    "shell_keep_pipe",
    // Selection manipulation
    "select_regex",
    "split_selection",
    "split_selection_on_newline",
    "merge_selections",
    "merge_consecutive_selections",
    "align_selections",
    "trim_selections",
    "collapse_selection",
    "flip_selections",
    "ensure_selections_forward",
    "keep_primary_selection",
    "remove_primary_selection",
    "copy_selection_on_next_line",
    "copy_selection_on_prev_line",
    "rotate_selections_backward",
    "rotate_selections_forward",
    "rotate_selection_contents_backward",
    "rotate_selection_contents_forward",
    "select_all",
    "extend_line_below",
    "extend_to_line_bounds",
    "shrink_to_line_bounds",
    "join_selections",
    "join_selections_space",
    "keep_selections",
    "remove_selections",
    "toggle_comments",
    "toggle_block_comments",
    "toggle_line_comments",
    "expand_selection",
    "shrink_selection",
    "select_prev_sibling",
    "select_next_sibling",
    "select_all_siblings",
    "select_all_children",
    "move_parent_node_end",
    "move_parent_node_start",
    // Search
    "search",
    "rsearch",
    "search_next",
    "search_prev",
    "extend_search_next",
    "extend_search_prev",
    "search_selection_detect_word_boundaries",
    "search_selection",
    // Modes
    "normal_mode",
    "select_mode",
    "exit_select_mode",
    "command_mode",
    // Goto
    "goto_file_start",
    "goto_column",
    "goto_last_line",
    "goto_file",
    "goto_window_top",
    "goto_window_center",
    "goto_window_bottom",
    "goto_definition",
    "goto_type_definition",
    "goto_reference",
    "goto_implementation",
    "goto_last_accessed_file",
    "goto_last_modified_file",
    "goto_next_buffer",
    "goto_previous_buffer",
    "goto_last_modification",
    "goto_word",
    // Match
    "match_brackets",
    "surround_add",
    "surround_replace",
    "surround_delete",
    "select_textobject_around",
    "select_textobject_inner",
    // View
    "align_view_center",
    "align_view_top",
    "align_view_bottom",
    "align_view_middle",
    "scroll_down",
    "scroll_up",
    // Window
    "rotate_view",
    "vsplit",
    "hsplit",
    "goto_file_hsplit",
    "goto_file_vsplit",
    "jump_view_left",
    "jump_view_down",
    "jump_view_up",
    "jump_view_right",
    "wclose",
    "wonly",
    "swap_view_left",
    "swap_view_down",
    "swap_view_up",
    "swap_view_right",
    // Space
    "file_picker",
    "file_picker_in_current_directory",
    "buffer_picker",
    "jumplist_picker",
    "changed_file_picker",
    "hover",
    "symbol_picker",
    "workspace_symbol_picker",
    "diagnostics_picker",
    "workspace_diagnostics_picker",
    "rename_symbol",
    "code_action",
    "select_references_to_symbol_under_cursor",
    "last_picker",
    "global_search",
    "command_palette",
    "paste_clipboard_after",
    "paste_clipboard_before",
    "yank_to_clipboard",
    "yank_main_selection_to_clipboard",
    "replace_selections_with_clipboard",
    // Unimpaired
    "goto_next_diag",
    "goto_prev_diag",
    "goto_first_diag",
    "goto_last_diag",
    "goto_next_function",
    "goto_prev_function",
    "goto_next_class",
    "goto_prev_class",
    "goto_next_parameter",
    "goto_prev_parameter",
    "goto_next_comment",
    "goto_prev_comment",
    "goto_next_test",
    "goto_prev_test",
    "goto_next_paragraph",
    "goto_prev_paragraph",
    "goto_next_change",
    "goto_prev_change",
    "goto_first_change",
    "goto_last_change",
    "add_newline_below",
    "add_newline_above",
    // Insert mode
    "commit_undo_checkpoint",
    "completion",
    "insert_register",
    "delete_word_backward",
    "delete_word_forward",
    "kill_to_line_start",
    "kill_to_line_end",
    "delete_char_backward",
    "delete_char_forward",
    "insert_newline",
    "insert_tab",
];

/// The minor-mode nodes: path, label, sticky.
const NORMAL_NODES: &[(&str, &str, bool)] = &[
    ("g", "goto", false),
    ("m", "match", false),
    ("z", "view", false),
    ("Z", "view", true),
    ("C-w", "window", false),
    ("space", "space", false),
    ("space w", "window", false),
    ("]", "right bracket", false),
    ("[", "left bracket", false),
];

/// Helix's default Normal-mode keymap.
const NORMAL: &[(&str, &str)] = &[
    // Movement
    ("h", "move_char_left"),
    ("left", "move_char_left"),
    ("l", "move_char_right"),
    ("right", "move_char_right"),
    ("j", "move_visual_line_down"),
    ("down", "move_visual_line_down"),
    ("k", "move_visual_line_up"),
    ("up", "move_visual_line_up"),
    ("w", "move_next_word_start"),
    ("b", "move_prev_word_start"),
    ("e", "move_next_word_end"),
    ("W", "move_next_long_word_start"),
    ("B", "move_prev_long_word_start"),
    ("E", "move_next_long_word_end"),
    ("t", "find_till_char"),
    ("f", "find_next_char"),
    ("T", "till_prev_char"),
    ("F", "find_prev_char"),
    ("G", "goto_line"),
    ("A-.", "repeat_last_motion"),
    ("home", "goto_line_start"),
    ("end", "goto_line_end"),
    ("C-b", "page_up"),
    ("pageup", "page_up"),
    ("C-f", "page_down"),
    ("pagedown", "page_down"),
    ("C-u", "page_cursor_half_up"),
    ("C-d", "page_cursor_half_down"),
    ("C-i", "jump_forward"),
    ("tab", "jump_forward"),
    ("C-o", "jump_backward"),
    ("C-s", "save_selection"),
    // Changes
    ("r", "replace"),
    ("R", "replace_with_yanked"),
    ("~", "switch_case"),
    ("`", "switch_to_lowercase"),
    ("A-`", "switch_to_uppercase"),
    ("i", "insert_mode"),
    ("a", "append_mode"),
    ("I", "insert_at_line_start"),
    ("A", "insert_at_line_end"),
    ("o", "open_below"),
    ("O", "open_above"),
    (".", "repeat_last_insert"),
    ("u", "undo"),
    ("U", "redo"),
    ("A-u", "earlier"),
    ("A-U", "later"),
    ("y", "yank"),
    ("p", "paste_after"),
    ("P", "paste_before"),
    ("\"", "select_register"),
    (">", "indent"),
    ("<", "unindent"),
    ("=", "format_selections"),
    ("d", "delete_selection"),
    ("A-d", "delete_selection_noyank"),
    ("c", "change_selection"),
    ("A-c", "change_selection_noyank"),
    ("C-a", "increment"),
    ("C-x", "decrement"),
    ("Q", "record_macro"),
    ("q", "replay_macro"),
    ("|", "shell_pipe"),
    ("A-|", "shell_pipe_to"),
    ("!", "shell_insert_output"),
    ("A-!", "shell_append_output"),
    ("$", "shell_keep_pipe"),
    // Selection manipulation
    ("s", "select_regex"),
    ("S", "split_selection"),
    ("A-s", "split_selection_on_newline"),
    ("A-minus", "merge_selections"),
    ("A-_", "merge_consecutive_selections"),
    ("&", "align_selections"),
    ("_", "trim_selections"),
    (";", "collapse_selection"),
    ("A-;", "flip_selections"),
    ("A-:", "ensure_selections_forward"),
    (",", "keep_primary_selection"),
    ("A-,", "remove_primary_selection"),
    ("C", "copy_selection_on_next_line"),
    ("A-C", "copy_selection_on_prev_line"),
    ("(", "rotate_selections_backward"),
    (")", "rotate_selections_forward"),
    ("A-(", "rotate_selection_contents_backward"),
    ("A-)", "rotate_selection_contents_forward"),
    ("%", "select_all"),
    ("x", "extend_line_below"),
    ("X", "extend_to_line_bounds"),
    ("A-x", "shrink_to_line_bounds"),
    ("J", "join_selections"),
    ("A-J", "join_selections_space"),
    ("K", "keep_selections"),
    ("A-K", "remove_selections"),
    ("C-c", "toggle_comments"),
    ("A-o", "expand_selection"),
    ("A-up", "expand_selection"),
    ("A-i", "shrink_selection"),
    ("A-down", "shrink_selection"),
    ("A-p", "select_prev_sibling"),
    ("A-left", "select_prev_sibling"),
    ("A-n", "select_next_sibling"),
    ("A-right", "select_next_sibling"),
    ("A-a", "select_all_siblings"),
    ("A-I", "select_all_children"),
    ("A-S-down", "select_all_children"),
    ("A-e", "move_parent_node_end"),
    ("A-b", "move_parent_node_start"),
    // Search
    ("/", "search"),
    ("?", "rsearch"),
    ("n", "search_next"),
    ("N", "search_prev"),
    ("*", "search_selection_detect_word_boundaries"),
    ("A-*", "search_selection"),
    // Modes
    ("v", "select_mode"),
    (":", "command_mode"),
    ("esc", "normal_mode"),
    // Goto
    ("g g", "goto_file_start"),
    ("g |", "goto_column"),
    ("g e", "goto_last_line"),
    ("g f", "goto_file"),
    ("g h", "goto_line_start"),
    ("g l", "goto_line_end"),
    ("g s", "goto_first_nonwhitespace"),
    ("g t", "goto_window_top"),
    ("g c", "goto_window_center"),
    ("g b", "goto_window_bottom"),
    ("g d", "goto_definition"),
    ("g y", "goto_type_definition"),
    ("g r", "goto_reference"),
    ("g i", "goto_implementation"),
    ("g a", "goto_last_accessed_file"),
    ("g m", "goto_last_modified_file"),
    ("g n", "goto_next_buffer"),
    ("g p", "goto_previous_buffer"),
    ("g .", "goto_last_modification"),
    ("g j", "move_line_down"),
    ("g k", "move_line_up"),
    ("g w", "goto_word"),
    // Match
    ("m m", "match_brackets"),
    ("m s", "surround_add"),
    ("m r", "surround_replace"),
    ("m d", "surround_delete"),
    ("m a", "select_textobject_around"),
    ("m i", "select_textobject_inner"),
    // View
    ("z z", "align_view_center"),
    ("z c", "align_view_center"),
    ("z t", "align_view_top"),
    ("z b", "align_view_bottom"),
    ("z m", "align_view_middle"),
    ("z j", "scroll_down"),
    ("z down", "scroll_down"),
    ("z k", "scroll_up"),
    ("z up", "scroll_up"),
    ("z C-f", "page_down"),
    ("z pagedown", "page_down"),
    ("z C-b", "page_up"),
    ("z pageup", "page_up"),
    ("z C-u", "page_cursor_half_up"),
    ("z C-d", "page_cursor_half_down"),
    ("Z z", "align_view_center"),
    ("Z c", "align_view_center"),
    ("Z t", "align_view_top"),
    ("Z b", "align_view_bottom"),
    ("Z m", "align_view_middle"),
    ("Z j", "scroll_down"),
    ("Z down", "scroll_down"),
    ("Z k", "scroll_up"),
    ("Z up", "scroll_up"),
    ("Z C-f", "page_down"),
    ("Z pagedown", "page_down"),
    ("Z C-b", "page_up"),
    ("Z pageup", "page_up"),
    ("Z C-u", "page_cursor_half_up"),
    ("Z C-d", "page_cursor_half_down"),
    // Window
    ("C-w w", "rotate_view"),
    ("C-w C-w", "rotate_view"),
    ("C-w v", "vsplit"),
    ("C-w C-v", "vsplit"),
    ("C-w s", "hsplit"),
    ("C-w C-s", "hsplit"),
    ("C-w f", "goto_file_hsplit"),
    ("C-w F", "goto_file_vsplit"),
    ("C-w h", "jump_view_left"),
    ("C-w C-h", "jump_view_left"),
    ("C-w left", "jump_view_left"),
    ("C-w j", "jump_view_down"),
    ("C-w C-j", "jump_view_down"),
    ("C-w down", "jump_view_down"),
    ("C-w k", "jump_view_up"),
    ("C-w C-k", "jump_view_up"),
    ("C-w up", "jump_view_up"),
    ("C-w l", "jump_view_right"),
    ("C-w C-l", "jump_view_right"),
    ("C-w right", "jump_view_right"),
    ("C-w q", "wclose"),
    ("C-w C-q", "wclose"),
    ("C-w o", "wonly"),
    ("C-w C-o", "wonly"),
    ("C-w H", "swap_view_left"),
    ("C-w J", "swap_view_down"),
    ("C-w K", "swap_view_up"),
    ("C-w L", "swap_view_right"),
    // Space
    ("space f", "file_picker"),
    ("space F", "file_picker_in_current_directory"),
    ("space b", "buffer_picker"),
    ("space j", "jumplist_picker"),
    ("space g", "changed_file_picker"),
    ("space k", "hover"),
    ("space s", "symbol_picker"),
    ("space S", "workspace_symbol_picker"),
    ("space d", "diagnostics_picker"),
    ("space D", "workspace_diagnostics_picker"),
    ("space r", "rename_symbol"),
    ("space a", "code_action"),
    ("space h", "select_references_to_symbol_under_cursor"),
    ("space '", "last_picker"),
    ("space /", "global_search"),
    ("space ?", "command_palette"),
    ("space c", "toggle_comments"),
    ("space C", "toggle_block_comments"),
    ("space A-c", "toggle_line_comments"),
    ("space p", "paste_clipboard_after"),
    ("space P", "paste_clipboard_before"),
    ("space y", "yank_to_clipboard"),
    ("space Y", "yank_main_selection_to_clipboard"),
    ("space R", "replace_selections_with_clipboard"),
    ("space w w", "rotate_view"),
    ("space w C-w", "rotate_view"),
    ("space w v", "vsplit"),
    ("space w C-v", "vsplit"),
    ("space w s", "hsplit"),
    ("space w C-s", "hsplit"),
    ("space w f", "goto_file_hsplit"),
    ("space w F", "goto_file_vsplit"),
    ("space w h", "jump_view_left"),
    ("space w C-h", "jump_view_left"),
    ("space w left", "jump_view_left"),
    ("space w j", "jump_view_down"),
    ("space w C-j", "jump_view_down"),
    ("space w down", "jump_view_down"),
    ("space w k", "jump_view_up"),
    ("space w C-k", "jump_view_up"),
    ("space w up", "jump_view_up"),
    ("space w l", "jump_view_right"),
    ("space w C-l", "jump_view_right"),
    ("space w right", "jump_view_right"),
    ("space w q", "wclose"),
    ("space w C-q", "wclose"),
    ("space w o", "wonly"),
    ("space w C-o", "wonly"),
    ("space w H", "swap_view_left"),
    ("space w J", "swap_view_down"),
    ("space w K", "swap_view_up"),
    ("space w L", "swap_view_right"),
    // Unimpaired
    ("] d", "goto_next_diag"),
    ("[ d", "goto_prev_diag"),
    ("] D", "goto_last_diag"),
    ("[ D", "goto_first_diag"),
    ("] f", "goto_next_function"),
    ("[ f", "goto_prev_function"),
    ("] t", "goto_next_class"),
    ("[ t", "goto_prev_class"),
    ("] a", "goto_next_parameter"),
    ("[ a", "goto_prev_parameter"),
    ("] c", "goto_next_comment"),
    ("[ c", "goto_prev_comment"),
    ("] T", "goto_next_test"),
    ("[ T", "goto_prev_test"),
    ("] p", "goto_next_paragraph"),
    ("[ p", "goto_prev_paragraph"),
    ("] g", "goto_next_change"),
    ("[ g", "goto_prev_change"),
    ("] G", "goto_last_change"),
    ("[ G", "goto_first_change"),
    ("] space", "add_newline_below"),
    ("[ space", "add_newline_above"),
];

/// Motions that extend in Select mode.
const SELECT_RENAMES: &[(&str, &str)] = &[
    ("move_char_left", "extend_char_left"),
    ("move_char_right", "extend_char_right"),
    ("move_visual_line_down", "extend_visual_line_down"),
    ("move_visual_line_up", "extend_visual_line_up"),
    ("move_line_down", "extend_line_down"),
    ("move_line_up", "extend_line_up"),
    ("move_next_word_start", "extend_next_word_start"),
    ("move_prev_word_start", "extend_prev_word_start"),
    ("move_next_word_end", "extend_next_word_end"),
    ("move_next_long_word_start", "extend_next_long_word_start"),
    ("move_prev_long_word_start", "extend_prev_long_word_start"),
    ("move_next_long_word_end", "extend_next_long_word_end"),
    ("find_till_char", "extend_till_char"),
    ("find_next_char", "extend_next_char"),
    ("till_prev_char", "extend_till_prev_char"),
    ("find_prev_char", "extend_prev_char"),
    ("goto_line_start", "extend_to_line_start"),
    ("goto_line_end", "extend_to_line_end"),
    ("goto_first_nonwhitespace", "extend_to_first_nonwhitespace"),
    ("goto_file_start", "extend_to_file_start"),
    ("goto_last_line", "extend_to_last_line"),
    ("goto_line", "extend_to_line"),
    ("goto_column", "extend_to_column"),
    ("search_next", "extend_search_next"),
    ("search_prev", "extend_search_prev"),
];

/// Select-mode keys that differ from Normal's beyond the renames.
const SELECT_EXTRA: &[(&str, &str)] = &[("v", "exit_select_mode"), ("esc", "exit_select_mode")];

/// Helix's default Insert-mode keymap. Typing, Enter, Backspace, Delete,
/// Tab and the arrows are left out: Godot's editor handles them, with its
/// auto-indent and completion.
const INSERT: &[(&str, &str)] = &[
    ("esc", "normal_mode"),
    ("C-s", "commit_undo_checkpoint"),
    ("C-x", "completion"),
    ("C-r", "insert_register"),
    ("C-w", "delete_word_backward"),
    ("A-backspace", "delete_word_backward"),
    ("A-d", "delete_word_forward"),
    ("A-del", "delete_word_forward"),
    ("C-u", "kill_to_line_start"),
    ("C-k", "kill_to_line_end"),
    ("C-h", "delete_char_backward"),
    ("C-d", "delete_char_forward"),
    ("C-j", "insert_newline"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(node: &KeyNode, path: &str) -> Option<KeyTrie> {
        node.get(&parse_path(path).unwrap()).cloned()
    }

    fn named(name: &'static str) -> Option<KeyTrie> {
        Some(KeyTrie::Leaf(vec![Command::Named(name)]))
    }

    #[test]
    fn defaults_have_nodes_and_select_extends() {
        let maps = Keymaps::default();
        assert_eq!(lookup(&maps.normal, "g g"), named("goto_file_start"));
        assert_eq!(lookup(&maps.normal, "space w h"), named("jump_view_left"));
        assert!(matches!(lookup(&maps.normal, "Z"), Some(KeyTrie::Node(n)) if n.sticky));
        assert_eq!(lookup(&maps.select, "w"), named("extend_next_word_start"));
        assert_eq!(lookup(&maps.select, "g l"), named("extend_to_line_end"));
        assert_eq!(lookup(&maps.select, "v"), named("exit_select_mode"));
        assert_eq!(lookup(&maps.normal, "w"), named("move_next_word_start"));
        assert_eq!(lookup(&maps.insert, "ret"), None);
    }

    #[test]
    fn merge_adds_into_nodes() {
        let mut maps = Keymaps::default();
        let mut user = KeyNode::default();
        user.bind(
            &parse_path("g q").unwrap(),
            KeyTrie::Leaf(vec![Command::Typable("w".into())]),
        );
        user.bind(
            &parse_path("w").unwrap(),
            KeyTrie::Leaf(vec![Command::Named("no_op")]),
        );
        maps.normal.merge(user);
        assert_eq!(
            lookup(&maps.normal, "g q"),
            Some(KeyTrie::Leaf(vec![Command::Typable("w".into())]))
        );
        assert_eq!(lookup(&maps.normal, "g g"), named("goto_file_start"));
        assert_eq!(lookup(&maps.normal, "w"), named("no_op"));
    }

    #[test]
    fn sequence_starters() {
        for key in [
            "g", "space", "C-w", "z", "Z", "m", "[", "]", "f", "r", "\"", "3",
        ] {
            assert!(starts_sequence(parse_key(key).unwrap()), "{key}");
        }
        for key in ["w", "C-h", "C-l", "0", "x", "esc"] {
            assert!(!starts_sequence(parse_key(key).unwrap()), "{key}");
        }
    }

    #[test]
    fn unknown_commands_are_refused() {
        assert!(Command::parse("move_char_left").is_ok());
        assert_eq!(Command::parse(":w"), Ok(Command::Typable("w".into())));
        assert!(Command::parse("fly").is_err());
    }
}

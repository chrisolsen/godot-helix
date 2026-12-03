//! The Helix engine: modes, the keymap, and the state the commands share.
//!
//! The engine owns a copy of the buffer text and the selection. The host
//! feeds it keys with [`Engine::process_key`] and applies the [`Effect`]s it
//! returns: text edits to mirror, view changes, and requests for things only
//! the host can do (save, pickers, LSP, the clipboard).

use std::collections::HashMap;

use super::changes::{diff, ChangeSet};
use super::key::{KeyCode, KeyEvent};
use super::keymap::{Command, KeyTrie, Keymaps};
use super::movement::{self, Direction, WordTarget};
use super::selection::{Range, Selection};
use super::text::Text;
use super::textobject::ObjectKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Normal,
    Select,
    Insert,
}

impl Mode {
    /// The label Helix shows in its status line.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Normal => "NOR",
            Self::Select => "SEL",
            Self::Insert => "INS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageKind {
    Info,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewAction {
    AlignTop,
    AlignCenter,
    AlignBottom,
    /// Centre the cursor horizontally.
    AlignMiddle,
    /// Scroll the view by this many lines, down when positive.
    ScrollLines(isize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowAction {
    Rotate,
    VSplit,
    HSplit,
    GotoFileHSplit,
    GotoFileVSplit,
    Left,
    Down,
    Up,
    Right,
    Close,
    Only,
    SwapLeft,
    SwapDown,
    SwapUp,
    SwapRight,
}

/// Things the engine asks the host to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HostAction {
    FilePicker,
    FilePickerInCurrentDirectory,
    BufferPicker,
    JumplistPicker,
    ChangedFilePicker,
    SymbolPicker,
    WorkspaceSymbolPicker,
    DiagnosticsPicker,
    WorkspaceDiagnosticsPicker,
    LastPicker,
    GlobalSearch,
    CommandPalette,
    Hover,
    RenameSymbol,
    CodeAction,
    SelectReferences,
    GotoDefinition,
    GotoTypeDefinition,
    GotoReference,
    GotoImplementation,
    GotoFile,
    GotoLastAccessedFile,
    GotoLastModifiedFile,
    NextBuffer,
    PreviousBuffer,
    NextDiagnostic,
    PrevDiagnostic,
    FirstDiagnostic,
    LastDiagnostic,
    Completion,
    FormatSelections,
    Window(WindowAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellKind {
    /// `|`: replace each selection with the command's output.
    Pipe,
    /// `A-|`: feed each selection to the command, ignore its output.
    PipeTo,
    /// `!`: insert the output before each selection.
    InsertOutput,
    /// `A-!`: append the output after each selection.
    AppendOutput,
    /// `$`: keep the selections the command exits 0 on.
    Keep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShellRequest {
    pub(crate) kind: ShellKind,
    pub(crate) command: String,
    /// One input per selection, in selection order.
    pub(crate) inputs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShellOutput {
    pub(crate) output: String,
    pub(crate) success: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    /// The engine's text changed; mirror it. Offsets are chars in the text
    /// as it was before this edit, and edits arrive in order.
    Edit(ChangeSet),
    SetClipboard(String),
    Message(MessageKind, String),
    View(ViewAction),
    Host(HostAction),
    /// A `:` command the engine does not run itself, such as `:w` or `:run`.
    Command {
        name: String,
        args: Vec<String>,
    },
    Shell(ShellRequest),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Viewport {
    pub(crate) first_line: usize,
    pub(crate) height: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Options {
    /// One level of indentation, inserted by `>` and auto-indent.
    pub(crate) indent_unit: String,
    pub(crate) comment_token: String,
    pub(crate) history_limit: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            indent_unit: "\t".to_owned(),
            comment_token: "#".to_owned(),
            history_limit: 1000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PromptKind {
    Command,
    Search { backward: bool },
    SelectRegex,
    Split,
    Keep { remove: bool },
    Shell(ShellKind),
}

impl PromptKind {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Command => ":",
            Self::Search { backward: false } => "search:",
            Self::Search { backward: true } => "rsearch:",
            Self::SelectRegex => "select:",
            Self::Split => "split:",
            Self::Keep { remove: false } => "keep:",
            Self::Keep { remove: true } => "remove:",
            Self::Shell(ShellKind::Pipe) => "pipe:",
            Self::Shell(ShellKind::PipeTo) => "pipe-to:",
            Self::Shell(ShellKind::InsertOutput) => "insert-output:",
            Self::Shell(ShellKind::AppendOutput) => "append-output:",
            Self::Shell(ShellKind::Keep) => "keep-pipe:",
        }
    }

    const fn is_search(self) -> bool {
        matches!(self, Self::Search { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prompt {
    pub(crate) kind: PromptKind,
    pub(crate) input: String,
    /// Cursor position in `input`, in chars.
    pub(crate) cursor: usize,
    /// The selection when the prompt opened, restored on cancel.
    pub(crate) origin: Selection,
    history_pos: Option<usize>,
    /// The register the prompt reads or writes, picked with `"`.
    register: Option<char>,
    awaiting_register: bool,
}

/// A command waiting for the char it takes, such as `f` or `r`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharArg {
    Find {
        dir: Direction,
        inclusive: bool,
        extend: bool,
    },
    Replace,
    SelectRegister,
    InsertRegister,
    SurroundAdd,
    SurroundDelete,
    SurroundReplaceFrom,
    SurroundReplaceTo(char),
    TextObject(ObjectKind),
}

impl CharArg {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Find {
                dir: Direction::Forward,
                inclusive: true,
                ..
            } => "f",
            Self::Find {
                dir: Direction::Forward,
                inclusive: false,
                ..
            } => "t",
            Self::Find {
                dir: Direction::Backward,
                inclusive: true,
                ..
            } => "F",
            Self::Find {
                dir: Direction::Backward,
                inclusive: false,
                ..
            } => "T",
            Self::Replace => "r",
            Self::SelectRegister => "\"",
            Self::InsertRegister => "C-r",
            Self::SurroundAdd => "ms",
            Self::SurroundDelete => "md",
            Self::SurroundReplaceFrom | Self::SurroundReplaceTo(_) => "mr",
            Self::TextObject(ObjectKind::Inside) => "mi",
            Self::TextObject(ObjectKind::Around) => "ma",
        }
    }
}

/// Where a key landed in the keymap.
enum Lookup {
    Node,
    Leaf(Vec<Command>),
    None,
}

/// A motion `A-.` can repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LastMotion {
    Find {
        ch: char,
        dir: Direction,
        inclusive: bool,
        extend: bool,
    },
    Paragraph(Direction),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub(super) text: Text,
    pub(super) selection: Selection,
}

#[derive(Debug, Default)]
pub(super) struct History {
    pub(super) undo: Vec<Snapshot>,
    pub(super) redo: Vec<Snapshot>,
    /// The state before the change being built.
    pub(super) pending: Option<Snapshot>,
}

const MAX_MACRO_DEPTH: usize = 16;

#[derive(Debug)]
pub(crate) struct Engine {
    pub(super) text: Text,
    pub(super) selection: Selection,
    pub(super) mode: Mode,
    pub(super) options: Options,
    pub(super) viewport: Viewport,
    pub(super) effects: Vec<Effect>,

    pub(super) keymaps: Keymaps,
    /// Keys typed into the keymap so far: the path to the open node.
    pub(super) key_path: Vec<KeyEvent>,
    pub(super) pending: Option<CharArg>,
    pub(super) count: Option<usize>,
    pub(super) register: Option<char>,
    pub(super) prompt: Option<Prompt>,

    pub(super) registers: HashMap<char, Vec<String>>,
    pub(super) clipboard: Option<String>,
    pub(super) history: History,
    pub(super) command_history: Vec<String>,
    pub(super) search_history: Vec<String>,

    pub(super) last_motion: Option<LastMotion>,
    pub(super) jumps: Vec<Selection>,
    pub(super) jump_index: usize,
    /// Selections `A-o` expanded from, for `A-i` to step back through.
    pub(super) expand_stack: Vec<Selection>,
    pub(super) last_modification: Option<usize>,

    /// Keys of the command now being typed, for `.`.
    pub(super) command_keys: Vec<KeyEvent>,
    /// Keys of the insert in progress, starting with the command that opened it.
    pub(super) insert_keys: Option<Vec<KeyEvent>>,
    pub(super) last_insert: Vec<KeyEvent>,
    pub(super) recording: Option<(char, Vec<KeyEvent>)>,
    pub(super) macros: HashMap<char, Vec<KeyEvent>>,
    pub(super) macro_depth: usize,
    /// The last key had no binding: in Normal or Select mode the host may
    /// give it to its own shortcuts; in Insert mode, with
    /// [`Self::host_types`], the host types it.
    pub(super) unhandled: bool,
    /// The host's editor does the typing in Insert mode (Godot, with its
    /// completion and auto-indent). Unbound keys are left to it, and the
    /// first keys of an Insert-mode sequence such as `j k` are typed by it
    /// and taken back if the sequence completes.
    pub(super) host_types: bool,
    /// How many keys of the open Insert-mode sequence the host typed.
    pub(super) insert_typed: usize,
}

/// One buffer's state, parked while another buffer is attached. Registers,
/// macros and prompt history are global, as in Helix, and stay on the engine.
#[derive(Debug)]
pub(crate) struct DocState {
    text: Text,
    selection: Selection,
    history: History,
    jumps: Vec<Selection>,
    jump_index: usize,
    last_modification: Option<usize>,
}

impl Engine {
    pub(crate) fn new(text: &str) -> Self {
        let text = Text::new(text);
        let selection = Selection::point(&text, 0);
        Self {
            text,
            selection,
            mode: Mode::Normal,
            options: Options::default(),
            viewport: Viewport {
                first_line: 0,
                height: 40,
            },
            effects: Vec::new(),
            keymaps: Keymaps::default(),
            key_path: Vec::new(),
            pending: None,
            count: None,
            register: None,
            prompt: None,
            registers: HashMap::new(),
            clipboard: None,
            history: History::default(),
            command_history: Vec::new(),
            search_history: Vec::new(),
            last_motion: None,
            jumps: Vec::new(),
            jump_index: 0,
            expand_stack: Vec::new(),
            last_modification: None,
            command_keys: Vec::new(),
            insert_keys: None,
            last_insert: Vec::new(),
            recording: None,
            macros: HashMap::new(),
            macro_depth: 0,
            unhandled: false,
            host_types: false,
            insert_typed: 0,
        }
    }

    // ── Host-facing accessors ────────────────────────────────────────────

    pub(crate) fn text(&self) -> &Text {
        &self.text
    }

    pub(crate) fn selection(&self) -> &Selection {
        &self.selection
    }

    pub(crate) fn mode(&self) -> Mode {
        self.mode
    }

    pub(crate) fn prompt(&self) -> Option<&Prompt> {
        self.prompt.as_ref()
    }

    pub(crate) fn options_mut(&mut self) -> &mut Options {
        &mut self.options
    }

    pub(crate) fn set_viewport(&mut self, viewport: Viewport) {
        self.viewport = viewport;
    }

    /// The host's clipboard contents, read by the `+` and `*` registers.
    pub(crate) fn set_clipboard(&mut self, contents: Option<String>) {
        self.clipboard = contents;
    }

    /// The register a macro is being recorded into.
    pub(crate) fn recording_register(&self) -> Option<char> {
        self.recording.as_ref().map(|(reg, _)| *reg)
    }

    /// Keys typed so far in an unfinished command, for the status line.
    pub(crate) fn pending_display(&self) -> String {
        let mut out = String::new();
        if let Some(reg) = self.register {
            out.push('"');
            out.push(reg);
        }
        if let Some(count) = self.count {
            out.push_str(&count.to_string());
        }
        for key in &self.key_path {
            if !out.is_empty() && !out.ends_with(|c: char| c.is_ascii_digit() || c == '"') {
                out.push(' ');
            }
            out.push_str(&key.notation());
        }
        if let Some(pending) = self.pending {
            if !self.key_path.is_empty() {
                out.push(' ');
            }
            out.push_str(pending.label());
        }
        out
    }

    /// Replace the selection, as when the user clicks or drags in the editor.
    pub(crate) fn set_selection(&mut self, selection: Selection) {
        let selection = selection.clamp(self.text.len());
        self.selection = if self.mode == Mode::Insert {
            selection
        } else {
            selection.min_width(&self.text)
        };
    }

    /// Take a text change made outside the engine. In Insert mode it joins
    /// the insert's undo step; otherwise it becomes its own step.
    pub(crate) fn sync_text(&mut self, text: &str) {
        let new = Text::new(text);
        if new == self.text {
            return;
        }
        let cs = diff(&self.text, &new);
        self.begin_change();
        let selection = cs.map_selection(&self.selection);
        self.text = new;
        self.set_selection(selection);
        if self.mode != Mode::Insert {
            self.commit_change();
        }
    }

    /// Forget the undo history, as Godot does when a file's whole text is
    /// replaced (a reload from disk).
    pub(crate) fn clear_history(&mut self) {
        self.commit_change();
        self.history = History::default();
    }

    /// Process one key and return what the host must do.
    pub(crate) fn process_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        self.unhandled = false;
        self.handle_key(key);
        std::mem::take(&mut self.effects)
    }

    /// Whether the last key had no binding in Normal or Select mode, so the
    /// host may give it to its own shortcuts instead.
    pub(crate) fn last_key_unhandled(&self) -> bool {
        self.unhandled
    }

    /// Leave typing in Insert mode to the host's editor. See
    /// [`Self::host_types`].
    pub(crate) fn set_host_types(&mut self, host_types: bool) {
        self.host_types = host_types;
    }

    /// Whether the keymap of the current mode binds `key` from where the
    /// typed keys left off.
    pub(crate) fn binds(&self, key: KeyEvent) -> bool {
        let mut path = self.key_path.clone();
        path.push(key);
        self.keymaps.for_mode(self.mode).get(&path).is_some()
    }

    /// Replace the keymaps, as a `config.toml` does.
    pub(crate) fn set_keymaps(&mut self, keymaps: Keymaps) {
        self.keymaps = keymaps;
        self.key_path.clear();
    }

    /// Whether `key` may read the `+` or `*` register, so the host only
    /// reads the system clipboard when it could matter.
    pub(crate) fn may_read_clipboard(&self, key: KeyEvent) -> bool {
        if matches!(self.register, Some('+' | '*')) {
            return true;
        }
        if self.pending == Some(CharArg::InsertRegister)
            || self.prompt.as_ref().is_some_and(|p| p.awaiting_register)
        {
            return true;
        }
        if let Some(prompt) = &self.prompt {
            return key.code == KeyCode::Enter
                && prompt.kind == PromptKind::Command
                && prompt.input.contains("clipboard-");
        }
        let mut path = self.key_path.clone();
        path.push(key);
        match self.keymaps.for_mode(self.mode).get(&path) {
            Some(KeyTrie::Leaf(commands)) => commands.iter().any(|c| match c {
                Command::Named(name) => name.contains("clipboard"),
                Command::Typable(line) => line.contains("clipboard"),
            }),
            _ => false,
        }
    }

    /// Back to plain Normal mode: leave Insert, close any prompt, and drop
    /// pending keys. The buffer and selection stay.
    pub(crate) fn reset_to_normal(&mut self) {
        if let Some(prompt) = self.prompt.take() {
            self.selection = prompt.origin;
        }
        if self.mode == Mode::Insert {
            self.exit_insert();
        }
        self.mode = Mode::Normal;
        self.pending = None;
        self.key_path.clear();
        self.insert_typed = 0;
        self.count = None;
        self.register = None;
        self.commit_change();
        self.selection = self.selection.clamp(self.text.len()).min_width(&self.text);
        self.effects.clear();
    }

    /// Park the current buffer and load `text`, restoring `state` if this
    /// buffer was open before. Changes made while it was parked become one
    /// undo step.
    pub(crate) fn switch_document(&mut self, text: &str, state: Option<DocState>) -> DocState {
        self.reset_to_normal();
        let parked = DocState {
            text: std::mem::take(&mut self.text),
            selection: std::mem::replace(
                &mut self.selection,
                Selection::point(&Text::default(), 0),
            ),
            history: std::mem::take(&mut self.history),
            jumps: std::mem::take(&mut self.jumps),
            jump_index: std::mem::take(&mut self.jump_index),
            last_modification: self.last_modification.take(),
        };
        self.expand_stack.clear();
        match state {
            Some(state) => {
                self.text = state.text;
                self.selection = state.selection;
                self.history = state.history;
                self.jumps = state.jumps;
                self.jump_index = state.jump_index;
                self.last_modification = state.last_modification;
                self.sync_text(text);
            }
            None => {
                self.text = Text::new(text);
                self.selection = Selection::point(&self.text, 0);
            }
        }
        self.selection = self.selection.clamp(self.text.len()).min_width(&self.text);
        parked
    }

    // ── Dispatch ─────────────────────────────────────────────────────────

    pub(super) fn handle_key(&mut self, key: KeyEvent) {
        if let Some((_, keys)) = &mut self.recording {
            keys.push(key);
        }
        if self.prompt.is_some() {
            self.handle_prompt_key(key);
        } else if self.mode == Mode::Insert {
            if let Some(keys) = &mut self.insert_keys {
                keys.push(key);
            }
            self.handle_insert_key(key);
        } else {
            if self.pending.is_none()
                && self.count.is_none()
                && self.register.is_none()
                && self.key_path.is_empty()
            {
                self.command_keys.clear();
            }
            self.command_keys.push(key);
            self.handle_normal_key(key);
            if self.mode == Mode::Insert && self.insert_keys.is_none() {
                self.insert_keys = Some(std::mem::take(&mut self.command_keys));
            }
        }
        if self.mode != Mode::Insert && self.prompt.is_none() {
            self.commit_change();
            self.selection = self.selection.clamp(self.text.len()).min_width(&self.text);
        }
    }

    pub(super) fn info(&mut self, msg: impl Into<String>) {
        self.effects
            .push(Effect::Message(MessageKind::Info, msg.into()));
    }

    pub(super) fn error(&mut self, msg: impl Into<String>) {
        self.effects
            .push(Effect::Message(MessageKind::Error, msg.into()));
    }

    pub(super) fn host(&mut self, action: HostAction) {
        self.effects.push(Effect::Host(action));
    }

    pub(super) fn take_count(&mut self) -> usize {
        self.count.take().unwrap_or(1).max(1)
    }

    pub(super) fn move_all(&mut self, f: impl Fn(&Text, Range) -> Range) {
        let text = &self.text;
        self.selection = self.selection.transform(|r| f(text, r));
    }

    /// Walk the keymap of the current mode one key further.
    fn lookup(&mut self, key: KeyEvent) -> Lookup {
        let mut path = std::mem::take(&mut self.key_path);
        let root = self.keymaps.for_mode(self.mode);
        let sticky = root.node(&path).is_some_and(|n| n.sticky);
        path.push(key);
        match root.get(&path) {
            Some(KeyTrie::Node(_)) => {
                self.key_path = path;
                Lookup::Node
            }
            Some(KeyTrie::Leaf(commands)) => {
                let commands = commands.clone();
                path.pop();
                if sticky {
                    self.key_path = path;
                }
                Lookup::Leaf(commands)
            }
            None => {
                path.pop();
                self.key_path = path;
                Lookup::None
            }
        }
    }

    pub(super) fn run_commands(&mut self, commands: &[Command]) {
        let had_count = self.count.is_some();
        let n = self.take_count();
        for command in commands {
            match command {
                Command::Named(name) => {
                    self.run_named(name, n, had_count);
                }
                Command::Typable(line) => self.run_command_line(line),
            }
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        if let Some(arg) = self.pending.take() {
            self.handle_char_arg(arg, key);
            return;
        }
        if self.key_path.is_empty() {
            if let Some(d) = key.plain_char().and_then(|c| c.to_digit(10)) {
                if d != 0 || self.count.is_some() {
                    let count = self.count.unwrap_or(0);
                    self.count = Some(count.saturating_mul(10).saturating_add(d as usize));
                    return;
                }
            }
        }
        match self.lookup(key) {
            Lookup::Node => {}
            Lookup::Leaf(commands) => self.run_commands(&commands),
            Lookup::None => {
                // An unbound key at the top level may be the host's; inside
                // a node (Esc included) it just closes the node.
                if self.key_path.is_empty() {
                    self.unhandled = true;
                }
                self.key_path.clear();
                self.count = None;
            }
        }
    }

    pub(super) fn word_motion(&mut self, target: WordTarget, n: usize, extend: bool) {
        self.move_all(|t, r| {
            let moved = movement::word(t, r, target, n);
            if extend {
                r.put_cursor(t, moved.cursor(), true)
            } else {
                moved
            }
        });
    }

    fn handle_char_arg(&mut self, arg: CharArg, key: KeyEvent) {
        let ch = match key.code {
            KeyCode::Char(ch) if !key.ctrl && !key.alt => ch,
            KeyCode::Enter => '\n',
            KeyCode::Tab => '\t',
            _ => {
                self.count = None;
                return;
            }
        };
        self.char_arg(arg, ch);
    }

    fn char_arg(&mut self, arg: CharArg, ch: char) {
        let n = self.take_count();
        match arg {
            CharArg::Find {
                dir,
                inclusive,
                extend,
            } => {
                self.last_motion = Some(LastMotion::Find {
                    ch,
                    dir,
                    inclusive,
                    extend,
                });
                self.find(ch, dir, inclusive, n, extend);
            }
            CharArg::Replace => self.replace_chars(ch),
            CharArg::SelectRegister => {
                self.register = Some(ch);
                // Keep the count typed before `"`.
                if n > 1 {
                    self.count = Some(n);
                }
            }
            CharArg::InsertRegister => self.insert_register(ch),
            CharArg::SurroundAdd => self.surround_add(ch),
            CharArg::SurroundDelete => self.surround_delete(ch, n),
            CharArg::SurroundReplaceFrom => {
                self.count = Some(n);
                self.pending = Some(CharArg::SurroundReplaceTo(ch));
            }
            CharArg::SurroundReplaceTo(from) => self.surround_replace(from, ch, n),
            CharArg::TextObject(kind) => self.select_textobject(ch, kind, n),
        }
    }

    fn find(&mut self, ch: char, dir: Direction, inclusive: bool, n: usize, extend: bool) {
        self.move_all(|t, r| movement::find_char(t, r, ch, dir, inclusive, n, extend).unwrap_or(r));
    }

    pub(super) fn repeat_last_motion(&mut self, n: usize) {
        match self.last_motion {
            Some(LastMotion::Find {
                ch,
                dir,
                inclusive,
                extend,
            }) => self.find(ch, dir, inclusive, n, extend),
            Some(LastMotion::Paragraph(dir)) => self.paragraph(dir, n),
            None => {}
        }
    }

    pub(super) fn paragraph(&mut self, dir: Direction, n: usize) {
        let extend = self.mode == Mode::Select;
        self.last_motion = Some(LastMotion::Paragraph(dir));
        self.move_all(|t, r| movement::paragraph(t, r, dir, n, extend));
    }

    pub(super) fn goto_pos(&mut self, pos: usize, extend: bool) {
        self.move_all(|t, r| r.put_cursor(t, pos, extend));
    }

    pub(super) fn goto_line(&mut self, line: usize, extend: bool) {
        self.push_jump();
        let line = line.min(self.text.line_count() - 1);
        let pos = self.text.first_non_whitespace(line);
        self.goto_pos(pos, extend);
    }

    pub(super) fn goto_line_start(&mut self, extend: bool) {
        self.move_all(|t, r| r.put_cursor(t, t.line_start(t.line_of(r.cursor())), extend));
    }

    pub(super) fn goto_line_end(&mut self, extend: bool) {
        self.move_all(|t, r| {
            let pos = movement::line_last_char(t, t.line_of(r.cursor()));
            r.put_cursor(t, pos, extend)
        });
    }

    /// Move the cursors and the view by `pages` screens.
    pub(super) fn page(&mut self, pages: f64, n: usize, extend: bool) {
        let lines = ((self.viewport.height.max(1) as f64) * pages.abs()).round() as usize * n;
        let lines = lines.max(1);
        let dir = if pages > 0.0 {
            Direction::Forward
        } else {
            Direction::Backward
        };
        self.move_all(|t, r| movement::vertical(t, r, dir, lines, extend));
        let signed = if pages > 0.0 {
            lines as isize
        } else {
            -(lines as isize)
        };
        self.effects
            .push(Effect::View(ViewAction::ScrollLines(signed)));
    }

    // ── Jumplist ─────────────────────────────────────────────────────────

    pub(super) fn push_jump(&mut self) {
        self.jumps.truncate(self.jump_index);
        if self.jumps.last() != Some(&self.selection) {
            self.jumps.push(self.selection.clone());
        }
        self.jump_index = self.jumps.len();
    }

    pub(super) fn jump_backward(&mut self, n: usize) {
        if self.jump_index == self.jumps.len() {
            if self.jumps.last() != Some(&self.selection) {
                self.jumps.push(self.selection.clone());
            } else {
                self.jump_index = self.jump_index.saturating_sub(1);
            }
        }
        if self.jump_index == 0 {
            return;
        }
        self.jump_index = self.jump_index.saturating_sub(n);
        self.restore_jump();
    }

    pub(super) fn jump_forward(&mut self, n: usize) {
        if self.jump_index + 1 >= self.jumps.len() {
            return;
        }
        self.jump_index = (self.jump_index + n).min(self.jumps.len() - 1);
        self.restore_jump();
    }

    fn restore_jump(&mut self) {
        if let Some(sel) = self.jumps.get(self.jump_index) {
            self.selection = sel.clamp(self.text.len()).min_width(&self.text);
        }
    }

    // ── Insert mode ──────────────────────────────────────────────────────

    pub(super) fn enter_insert(&mut self, at: InsertAt) {
        let text = &self.text;
        self.selection = match at {
            InsertAt::SelectionStart => self.selection.transform(|r| Range::new(r.to(), r.from())),
            InsertAt::SelectionEnd => self.selection.transform(|r| Range::new(r.from(), r.to())),
            InsertAt::LineStart => self.selection.transform(|r| {
                let pos = text.first_non_whitespace(text.line_of(r.from()));
                Range::new(pos, pos)
            }),
            InsertAt::LineEnd => self.selection.transform(|r| {
                let last = if r.to() > r.from() {
                    r.to() - 1
                } else {
                    r.to()
                };
                let pos = text.line_end(text.line_of(last));
                Range::new(pos, pos)
            }),
        };
        self.begin_change();
        self.mode = Mode::Insert;
    }

    pub(super) fn exit_insert(&mut self) {
        self.mode = Mode::Normal;
        self.commit_change();
        if let Some(keys) = self.insert_keys.take() {
            self.last_insert = keys;
        }
        self.selection = self.selection.min_width(&self.text);
    }

    pub(super) fn repeat_insert(&mut self, n: usize) {
        if self.last_insert.is_empty() || self.macro_depth >= MAX_MACRO_DEPTH {
            return;
        }
        let keys = self.last_insert.clone();
        self.macro_depth += 1;
        for _ in 0..n {
            for key in &keys {
                self.handle_key(*key);
            }
        }
        self.macro_depth -= 1;
        // The replay re-recorded itself; keep it as the last insert.
        self.last_insert = keys;
    }

    fn handle_insert_key(&mut self, key: KeyEvent) {
        if self.pending == Some(CharArg::InsertRegister) {
            self.pending = None;
            if let Some(ch) = key.plain_char() {
                self.insert_register(ch);
            }
            return;
        }
        // While replaying `.` or a macro there is no host typing.
        let host_types = self.host_types && self.macro_depth == 0;
        match self.lookup(key) {
            Lookup::Node if host_types && key.plain_char().is_some() => {
                // The start of a sequence such as `j k`: the host types it,
                // and it is taken back if the sequence completes.
                self.insert_typed += 1;
                self.unhandled = true;
            }
            Lookup::Node => {}
            Lookup::Leaf(commands) => {
                for _ in 0..std::mem::take(&mut self.insert_typed) {
                    self.delete_char(Direction::Backward);
                }
                self.run_commands(&commands);
            }
            Lookup::None => {
                // A sequence that did not complete: its keys were text after
                // all, as the host already typed them, or as typed here.
                let typed = std::mem::take(&mut self.key_path);
                let host_typed = std::mem::take(&mut self.insert_typed);
                if !host_typed_all(host_typed, &typed) {
                    for k in &typed {
                        self.raw_insert_key(*k);
                    }
                }
                if typed.is_empty() {
                    self.raw_insert_key(key);
                } else {
                    self.handle_insert_key(key);
                }
            }
        }
    }

    /// An Insert-mode key no keymap binds: what an editor does with it.
    /// In Godot these normally go to the editor itself; the engine runs
    /// them when replaying `.` and macros.
    fn raw_insert_key(&mut self, key: KeyEvent) {
        if self.host_types && self.macro_depth == 0 {
            // Godot types it, with its auto-indent and completion.
            self.unhandled = true;
            return;
        }
        let name = match key.notation().as_str() {
            "backspace" | "S-backspace" => "delete_char_backward",
            "del" => "delete_char_forward",
            "ret" => "insert_newline",
            "tab" => "insert_tab",
            "up" => "move_line_up",
            "down" => "move_line_down",
            "left" => "move_char_left",
            "right" => "move_char_right",
            "home" => "goto_line_start",
            "end" => "goto_line_end_newline",
            "pageup" => "page_up",
            "pagedown" => "page_down",
            _ => {
                if let Some(ch) = key.plain_char() {
                    let mut buf = [0u8; 4];
                    self.insert_text(ch.encode_utf8(&mut buf));
                }
                return;
            }
        };
        self.run_named(name, 1, false);
    }

    pub(super) fn insert_move(&mut self, f: impl Fn(&Text, usize) -> usize) {
        let text = &self.text;
        self.selection = self.selection.transform(|r| {
            let pos = f(text, r.head);
            Range::new(pos, pos)
        });
    }

    // ── Prompt ───────────────────────────────────────────────────────────

    pub(super) fn open_prompt(&mut self, kind: PromptKind) {
        self.prompt = Some(Prompt {
            kind,
            input: String::new(),
            cursor: 0,
            origin: self.selection.clone(),
            history_pos: None,
            register: self.register.take(),
            awaiting_register: false,
        });
    }

    fn handle_prompt_key(&mut self, key: KeyEvent) {
        let Some(mut prompt) = self.prompt.take() else {
            return;
        };
        if prompt.awaiting_register {
            prompt.awaiting_register = false;
            if let Some(reg) = key.plain_char() {
                let value = self.read_register(reg).join("\n");
                insert_in_prompt(&mut prompt, &value);
            }
            self.prompt = Some(prompt);
            self.preview_prompt();
            return;
        }
        let len = prompt.input.chars().count();
        let cur = prompt.cursor;
        match key.notation().as_str() {
            "esc" | "C-c" => {
                self.selection = prompt.origin;
                return;
            }
            "ret" => {
                self.submit_prompt(prompt);
                return;
            }
            "backspace" | "C-h" | "S-backspace" => {
                if prompt.input.is_empty() {
                    self.selection = prompt.origin;
                    return;
                }
                if prompt.cursor > 0 {
                    remove_chars(&mut prompt, cur - 1, cur);
                }
            }
            "del" | "C-d" => {
                if prompt.cursor < len {
                    remove_chars(&mut prompt, cur, cur + 1);
                }
            }
            "left" | "C-b" => prompt.cursor = prompt.cursor.saturating_sub(1),
            "right" | "C-f" => prompt.cursor = (prompt.cursor + 1).min(len),
            "home" | "C-a" => prompt.cursor = 0,
            "end" | "C-e" => prompt.cursor = len,
            "C-left" | "A-b" => prompt.cursor = prompt_word_start(&prompt.input, prompt.cursor),
            "C-right" | "A-f" => prompt.cursor = prompt_word_end(&prompt.input, prompt.cursor),
            "C-w" | "A-backspace" | "C-backspace" => {
                let start = prompt_word_start(&prompt.input, prompt.cursor);
                remove_chars(&mut prompt, start, cur);
            }
            "A-d" | "A-del" | "C-del" => {
                let end = prompt_word_end(&prompt.input, prompt.cursor);
                remove_chars(&mut prompt, cur, end);
            }
            "C-u" => remove_chars(&mut prompt, 0, cur),
            "C-k" => remove_chars(&mut prompt, cur, len),
            "C-r" => prompt.awaiting_register = true,
            "C-s" => {
                let primary = self.selection.primary();
                let word =
                    super::textobject::select(&self.text, primary, 'w', ObjectKind::Inside, 1)
                        .map(|r| self.text.slice(r.from(), r.to()))
                        .unwrap_or_default();
                insert_in_prompt(&mut prompt, &word);
            }
            "up" | "C-p" => self.prompt_history(&mut prompt, true),
            "down" | "C-n" => self.prompt_history(&mut prompt, false),
            _ => {
                if let Some(ch) = key.plain_char() {
                    insert_in_prompt(&mut prompt, &ch.to_string());
                }
            }
        }
        self.prompt = Some(prompt);
        self.preview_prompt();
    }

    fn prompt_history(&mut self, prompt: &mut Prompt, older: bool) {
        let history = if prompt.kind == PromptKind::Command {
            &self.command_history
        } else {
            &self.search_history
        };
        if history.is_empty() {
            return;
        }
        let pos = match (prompt.history_pos, older) {
            (None, true) => history.len() - 1,
            (None, false) => return,
            (Some(p), true) => p.saturating_sub(1),
            (Some(p), false) if p + 1 < history.len() => p + 1,
            (Some(_), false) => {
                prompt.history_pos = None;
                prompt.input.clear();
                prompt.cursor = 0;
                return;
            }
        };
        prompt.history_pos = Some(pos);
        prompt.input = history[pos].clone();
        prompt.cursor = prompt.input.chars().count();
    }

    /// Incremental search: select the match for the input so far.
    fn preview_prompt(&mut self) {
        let Some(prompt) = &self.prompt else {
            return;
        };
        if let PromptKind::Search { backward } = prompt.kind {
            let origin = prompt.origin.clone();
            let input = prompt.input.clone();
            self.selection = origin.clone();
            if input.is_empty() {
                return;
            }
            let dir = if backward {
                Direction::Backward
            } else {
                Direction::Forward
            };
            if let Ok(re) = super::ops::compile_regex(&input) {
                if let Some(range) = self.find_match(&re, origin.primary(), dir) {
                    self.selection = replace_primary(&origin, range.0);
                }
            }
        }
    }

    fn submit_prompt(&mut self, prompt: Prompt) {
        let input = prompt.input.clone();
        let history = if prompt.kind == PromptKind::Command {
            &mut self.command_history
        } else {
            &mut self.search_history
        };
        if !input.is_empty() && history.last() != Some(&input) {
            history.push(input.clone());
        }
        self.selection = prompt.origin.clone();
        match prompt.kind {
            PromptKind::Command => self.run_command_line(&input),
            PromptKind::Search { backward } => {
                if input.is_empty() {
                    return;
                }
                let reg = prompt.register.unwrap_or('/');
                self.registers.insert(reg, vec![input]);
                self.register = Some(reg);
                let dir = if backward {
                    Direction::Backward
                } else {
                    Direction::Forward
                };
                let add = self.mode == Mode::Select;
                self.search_next(dir, 1, add);
            }
            PromptKind::SelectRegex => self.select_regex(&input, false),
            PromptKind::Split => self.select_regex(&input, true),
            PromptKind::Keep { remove } => self.keep_selections(&input, remove),
            PromptKind::Shell(kind) => {
                if input.is_empty() {
                    return;
                }
                let inputs = match kind {
                    ShellKind::Pipe | ShellKind::PipeTo | ShellKind::Keep => self.fragments(),
                    ShellKind::InsertOutput | ShellKind::AppendOutput => {
                        vec![String::new(); self.selection.len()]
                    }
                };
                self.effects.push(Effect::Shell(ShellRequest {
                    kind,
                    command: input,
                    inputs,
                }));
            }
        }
    }

    // ── Undo history ─────────────────────────────────────────────────────

    pub(super) fn begin_change(&mut self) {
        if self.history.pending.is_none() {
            self.history.pending = Some(Snapshot {
                text: self.text.clone(),
                selection: self.selection.clone(),
            });
        }
    }

    pub(super) fn commit_change(&mut self) {
        if let Some(snapshot) = self.history.pending.take() {
            if snapshot.text != self.text {
                self.history.undo.push(snapshot);
                self.history.redo.clear();
                let limit = self.options.history_limit.max(1);
                if self.history.undo.len() > limit {
                    let excess = self.history.undo.len() - limit;
                    self.history.undo.drain(..excess);
                }
            }
        }
    }

    pub(super) fn undo(&mut self, n: usize) {
        self.commit_change();
        for _ in 0..n {
            let Some(snapshot) = self.history.undo.pop() else {
                self.info("Already at oldest change");
                return;
            };
            let current = self.restore(snapshot);
            self.history.redo.push(current);
        }
    }

    pub(super) fn redo(&mut self, n: usize) {
        self.commit_change();
        for _ in 0..n {
            let Some(snapshot) = self.history.redo.pop() else {
                self.info("Already at newest change");
                return;
            };
            let current = self.restore(snapshot);
            self.history.undo.push(current);
        }
    }

    /// Swap in `snapshot` and return the state it replaced.
    fn restore(&mut self, snapshot: Snapshot) -> Snapshot {
        let cs = diff(&self.text, &snapshot.text);
        if let Some(first) = cs.changes().first() {
            self.last_modification = Some(first.from);
        }
        self.effects.push(Effect::Edit(cs));
        let current = Snapshot {
            text: std::mem::replace(&mut self.text, snapshot.text),
            selection: std::mem::replace(&mut self.selection, snapshot.selection),
        };
        self.selection = self.selection.clamp(self.text.len()).min_width(&self.text);
        current
    }

    // ── Macros ───────────────────────────────────────────────────────────

    pub(super) fn toggle_macro_recording(&mut self) {
        if let Some((reg, mut keys)) = self.recording.take() {
            keys.pop(); // The `Q` that stopped the recording.
            self.info(format!("Recorded to register [{reg}]"));
            self.macros.insert(reg, keys);
        } else {
            let reg = self.register.take().unwrap_or('@');
            self.info(format!("Recording to register [{reg}]"));
            self.recording = Some((reg, Vec::new()));
        }
    }

    pub(super) fn replay_macro(&mut self, n: usize) {
        let reg = self.register.take().unwrap_or('@');
        if self.recording.as_ref().is_some_and(|(r, _)| *r == reg) {
            self.error(format!(
                "Cannot replay register [{reg}] while recording to it"
            ));
            return;
        }
        let Some(keys) = self.macros.get(&reg).cloned() else {
            self.error(format!("Register [{reg}] is empty"));
            return;
        };
        if self.macro_depth >= MAX_MACRO_DEPTH {
            self.error("Macro recursion limit reached");
            return;
        }
        self.macro_depth += 1;
        for _ in 0..n {
            for key in &keys {
                self.handle_key(*key);
            }
        }
        self.macro_depth -= 1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InsertAt {
    SelectionStart,
    SelectionEnd,
    LineStart,
    LineEnd,
}

/// `origin` with its primary range swapped for `range`.
pub(super) fn replace_primary(origin: &Selection, range: Range) -> Selection {
    let mut ranges = origin.ranges().to_vec();
    let primary = origin.primary_index();
    ranges[primary] = range;
    Selection::new(ranges, primary)
}

/// Whether the host typed every key of an abandoned sequence itself.
fn host_typed_all(host_typed: usize, keys: &[KeyEvent]) -> bool {
    host_typed > 0 && host_typed == keys.len()
}

fn byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(i, _)| i)
}

fn insert_in_prompt(prompt: &mut Prompt, value: &str) {
    let at = byte_index(&prompt.input, prompt.cursor);
    prompt.input.insert_str(at, value);
    prompt.cursor += value.chars().count();
    prompt.history_pos = None;
}

fn remove_chars(prompt: &mut Prompt, from: usize, to: usize) {
    let a = byte_index(&prompt.input, from);
    let b = byte_index(&prompt.input, to);
    prompt.input.replace_range(a..b, "");
    prompt.cursor = from;
    prompt.history_pos = None;
}

fn prompt_word_start(input: &str, cursor: usize) -> usize {
    let chars: Vec<char> = input.chars().collect();
    let mut i = cursor.min(chars.len());
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    while i > 0 && !chars[i - 1].is_whitespace() {
        i -= 1;
    }
    i
}

fn prompt_word_end(input: &str, cursor: usize) -> usize {
    let chars: Vec<char> = input.chars().collect();
    let mut i = cursor.min(chars.len());
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    while i < chars.len() && !chars[i].is_whitespace() {
        i += 1;
    }
    i
}

//! The plugin's controller: drives the Helix engine from Godot.
//!
//! One [`Engine`] serves every script tab. Attaching to a `CodeEdit` loads
//! its buffer into the engine (parking the previous one); each key goes
//! through [`HelixController::process_cycle`], and the engine's effects are
//! mirrored into the `CodeEdit` by [`mirror`].
//!
//! In Insert mode Godot does the typing, so its auto-indent, auto-closing
//! brackets and code completion all work. Only the keys Helix binds in
//! Insert mode (Esc, the `C-` editing keys) reach the engine; the rest pass
//! through, and the engine catches up from the `CodeEdit`'s text and carets
//! before the next key and on `text_changed`.

mod completion;
pub(crate) mod filetype;
mod keys;
pub(crate) mod mirror;

use std::collections::{HashMap, HashSet};

use crate::keys::KeyEvent as InputKey;
use godot::classes::CodeEdit;
use godot::prelude::*;

use crate::bridge::clipboard::{ClipboardPort, GodotClipboard};
use crate::bridge::port::IdeCapable;
use crate::bridge::port_impl::CodeEditPort;
use crate::helix::{
    DocState, Effect, Engine, HostAction, MessageKind, Mode, ShellKind, ShellOutput, ShellRequest,
    Text, ViewAction, Viewport, WindowAction,
};
use crate::host::{HostRequest, HostResult, SecurityPolicy};
use crate::plugin::PendingUiAction;
use crate::settings::{FileAccessScope, ShellExecution};
use crate::types::{CharLineCol, CursorStyle, Mode as UiMode, StatusMessage, UiSnapshot};

use mirror::CaretReading;

pub(crate) use keys::{from_helix as from_helix_key, to_helix as to_helix_key};

/// What a key's handling did, for the plugin's input routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PipelineOutcome {
    /// Not ours: Godot gets the key.
    Passthrough,
    /// The engine took the key, and may have moved the carets.
    EngineConsumed,
}

impl PipelineOutcome {
    pub(crate) fn should_mark_handled(self) -> bool {
        self == Self::EngineConsumed
    }

    pub(crate) fn may_have_moved_cursor(self) -> bool {
        self == Self::EngineConsumed
    }

    pub(crate) fn log_label(self) -> &'static str {
        match self {
            Self::Passthrough => "passthrough",
            Self::EngineConsumed => "engine-consumed",
        }
    }
}

/// The `CodeEdit` the engine is attached to, and what was last mirrored
/// into it, so changes made by Godot or the user can be told apart.
struct Attached {
    /// The `CodeEdit`'s text as of the last sync.
    mirror: Text,
    /// `CodeEdit::get_version()` when `mirror` was taken.
    version: u32,
    /// The carets as of the last sync.
    carets: Vec<CaretReading>,
}

pub(crate) struct HelixController {
    engine: Engine,
    /// The buffer whose state is loaded in the engine, attached or not.
    loaded: Option<InstanceId>,
    /// Every other buffer's parked state.
    parked: HashMap<InstanceId, DocState>,
    attached: Option<Attached>,
    message: StatusMessage,
    pending_ui_actions: Vec<PendingUiAction>,
    security_policy: SecurityPolicy,
    passthrough_keys: HashSet<InputKey>,
    timeoutlen: u32,
    /// Effects applied during the last key.
    operations: u32,
}

impl HelixController {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            engine: {
                let mut engine = Engine::new("");
                engine.set_host_types(true);
                engine
            },
            loaded: None,
            parked: HashMap::new(),
            attached: None,
            message: StatusMessage::None,
            pending_ui_actions: Vec::new(),
            security_policy: SecurityPolicy {
                shell_execution: ShellExecution::Disabled,
                file_access_scope: FileAccessScope::ProjectOnly,
            },
            passthrough_keys: HashSet::new(),
            timeoutlen: 1000,
            operations: 0,
        }
    }

    // ── Attach and detach ────────────────────────────────────────────────

    pub(crate) fn is_attached(&self) -> bool {
        self.attached.is_some()
    }

    /// Load `editor`'s buffer into the engine.
    pub(crate) fn attach_session(&mut self, mut editor: Gd<CodeEdit>) {
        let id = editor.instance_id();
        let text = editor.get_text().to_string();
        if self.loaded == Some(id) {
            self.engine.sync_text(&text);
        } else {
            let saved = self.parked.remove(&id);
            let previous = self.engine.switch_document(&text, saved);
            if let Some(prev_id) = self.loaded.replace(id) {
                self.parked.insert(prev_id, previous);
            }
        }
        let version = editor.get_version();
        self.attached = Some(Attached {
            mirror: Text::new(&text),
            version,
            carets: Vec::new(),
        });
        self.push_selection(&mut editor);
    }

    pub(crate) fn detach_session(&mut self) {
        self.attached = None;
    }

    /// Drop the parked state of buffers whose editor is gone.
    pub(crate) fn sweep_stale_buffers(&mut self) {
        self.parked
            .retain(|id, _| Gd::<CodeEdit>::try_from_instance_id(*id).is_ok());
        if self
            .loaded
            .is_some_and(|id| Gd::<CodeEdit>::try_from_instance_id(id).is_err())
            && self.attached.is_none()
        {
            self.loaded = None;
        }
    }

    /// Leave Insert mode, close any prompt and drop pending keys, as when the
    /// user switches tabs. Returns whether anything changed.
    pub(crate) fn exit_mode_via_pipeline(&mut self, editor: &mut Gd<CodeEdit>) -> bool {
        let busy = self.engine.mode() != Mode::Normal
            || self.engine.prompt().is_some()
            || !self.engine.pending_display().is_empty();
        if busy {
            self.sync_from_editor(editor);
            self.engine.reset_to_normal();
            self.push_selection(editor);
        }
        busy
    }

    /// Leave Godot with one caret and no selection.
    pub(crate) fn cleanup_visual_artifacts(&mut self, _id: InstanceId, editor: &mut Gd<CodeEdit>) {
        editor.deselect();
        editor.remove_secondary_carets();
    }

    pub(crate) fn engine_reset_parser(&mut self) {
        self.engine.reset_to_normal();
    }

    pub(crate) fn force_cleanup_without_editor(&mut self) {
        self.engine.reset_to_normal();
        self.attached = None;
    }

    pub(crate) fn recover_from_panic(&mut self, editor: &mut Gd<CodeEdit>) {
        self.engine.reset_to_normal();
        if let Some(attached) = &mut self.attached {
            // Re-read everything from the editor: the panic may have left
            // the mirror half-updated.
            attached.version = u32::MAX;
            attached.carets.clear();
        }
        self.sync_from_editor(editor);
        self.push_selection(editor);
        self.message =
            StatusMessage::Error(String::from("GodotHelix recovered from an internal error"));
    }

    // Kept for the plugin's lifecycle calls; Helix has no state they touch.
    pub(crate) fn restore_buffer_engine_state(&mut self, _id: InstanceId) {}
    pub(crate) fn save_buffer_engine_state(&mut self, _id: InstanceId, _editor: &Gd<CodeEdit>) {}
    pub(crate) fn clear_multi_cursor_on_detach(&mut self) {}
    pub(crate) fn clear_highlight_yank(&mut self) {}
    pub(crate) fn reset_transients(&mut self) {}
    pub(crate) fn sync_auto_pairs(&mut self, _editor: &Gd<CodeEdit>) {}

    /// Whether the engine binds `key` in the current mode, so a panel
    /// binding on the same chord yields to it (a `[keys.normal]` remap of
    /// `C-h` beats the panel's focus move).
    pub(crate) fn could_start_mapping(&self, key: InputKey) -> bool {
        keys::to_helix(key).is_some_and(|key| self.engine.binds(key))
    }

    pub(crate) fn timeoutlen(&self) -> u32 {
        self.timeoutlen
    }

    pub(crate) fn take_pending_ui_actions(&mut self) -> Vec<PendingUiAction> {
        std::mem::take(&mut self.pending_ui_actions)
    }

    pub(crate) fn show_status(&mut self, message: StatusMessage) {
        self.message = message;
    }

    // ── Settings ─────────────────────────────────────────────────────────

    pub(crate) fn apply_settings(&mut self, snapshot: &crate::settings::SettingsSnapshot) {
        self.security_policy = SecurityPolicy {
            shell_execution: snapshot.shell_execution,
            file_access_scope: snapshot.file_access_scope,
        };
        self.passthrough_keys = snapshot.passthrough_keys.iter().copied().collect();
        self.timeoutlen = u32::try_from(snapshot.timeoutlen).unwrap_or(1000);
    }

    /// Godot's indent settings are the source of truth for `>`, `<` and
    /// auto-indent.
    pub(crate) fn sync_indent(&mut self, use_spaces: bool, indent_size: usize, _tab_size: usize) {
        self.engine.options_mut().indent_unit = indent_unit(use_spaces, indent_size);
    }

    pub(crate) fn sync_indent_if_changed(
        &mut self,
        use_spaces: bool,
        indent_size: usize,
        _tab_size: usize,
    ) -> bool {
        let unit = indent_unit(use_spaces, indent_size);
        let changed = self.engine.options_mut().indent_unit != unit;
        self.engine.options_mut().indent_unit = unit;
        changed
    }

    /// The comment token `C-c` uses comes from the editor's line-comment
    /// delimiter (`#` for GDScript, `//` for shaders and C#).
    pub(crate) fn setup_filetype(&mut self, _id: InstanceId, signals: &filetype::Signals) {
        let token = filetype::line_comment_delimiter(&signals.comment_delimiters).unwrap_or("#");
        self.engine.options_mut().comment_token = token.to_owned();
    }

    /// Use the keymaps a `config.toml` gave.
    pub(crate) fn set_keymaps(&mut self, keymaps: crate::helix::keymap::Keymaps) {
        self.engine.set_keymaps(keymaps);
    }

    // ── Keys ─────────────────────────────────────────────────────────────

    /// The engine's mode, in the terms the plugin's UI and key routing use.
    pub(crate) fn mode(&self) -> UiMode {
        if self.engine.prompt().is_some() {
            return UiMode::Prompt;
        }
        match self.engine.mode() {
            Mode::Normal => UiMode::Normal,
            Mode::Select => UiMode::Select,
            Mode::Insert => UiMode::Insert,
        }
    }

    pub(crate) fn process_cycle(
        &mut self,
        key: InputKey,
        editor: &mut Gd<CodeEdit>,
        plan: crate::actions::resolve::OverlayPlan,
    ) -> PipelineOutcome {
        self.operations = 0;
        if self.attached.is_none() || self.passthrough_keys.contains(&key) {
            return PipelineOutcome::Passthrough;
        }
        let Some(key) = keys::to_helix(key) else {
            return PipelineOutcome::Passthrough;
        };
        self.sync_from_editor(editor);
        self.message = StatusMessage::None;

        let insert = self.engine.mode() == Mode::Insert && self.engine.prompt().is_none();
        if insert {
            // The completion popup's own keys come first.
            match completion::dispatch_overlay(editor, &plan) {
                crate::actions::resolve::Disposition::Consume => {
                    return PipelineOutcome::EngineConsumed;
                }
                crate::actions::resolve::Disposition::Handoff => {
                    return PipelineOutcome::Passthrough;
                }
                crate::actions::resolve::Disposition::Ignore => {}
            }
        }
        if insert && key.code == crate::helix::KeyCode::Esc {
            let mut port = CodeEditPort(editor, &mut self.pending_ui_actions);
            if port.completion_popup_open() {
                port.cancel_code_completion();
            }
        }

        self.engine.set_viewport(Viewport {
            first_line: usize::try_from(editor.get_first_visible_line()).unwrap_or(0),
            height: usize::try_from(editor.get_visible_line_count())
                .unwrap_or(1)
                .max(1),
        });
        if self.engine.may_read_clipboard(key) {
            self.engine.set_clipboard(Some(GodotClipboard.read()));
        }

        let effects = self.engine.process_key(key);
        let unhandled = self.engine.last_key_unhandled();
        if insert && unhandled && effects.is_empty() && self.engine.mode() == Mode::Insert {
            // Godot types it; the engine catches up before the next key.
            return PipelineOutcome::Passthrough;
        }
        self.apply_effects(effects, editor);
        if insert && unhandled {
            return PipelineOutcome::Passthrough;
        }

        // An unbound chord or function key belongs to Godot (F5, Ctrl+Z,
        // the user's editor shortcuts). An unbound plain key is swallowed,
        // so it never types into the buffer outside Insert mode.
        if unhandled && (key.ctrl || key.alt || matches!(key.code, crate::helix::KeyCode::F(_))) {
            return PipelineOutcome::Passthrough;
        }
        PipelineOutcome::EngineConsumed
    }

    // ── Keeping the engine and the editor in step ────────────────────────

    /// Take in whatever changed in the editor since the last sync: Godot's
    /// typing in Insert mode, a find-and-replace, a click or a drag.
    fn sync_from_editor(&mut self, editor: &mut Gd<CodeEdit>) {
        let Some(attached) = &mut self.attached else {
            return;
        };
        let version = editor.get_version();
        if version != attached.version {
            let text = editor.get_text().to_string();
            if text != attached.mirror.to_string() {
                self.engine.sync_text(&text);
                attached.mirror = Text::new(&text);
            }
            attached.version = version;
        }
        let port = CodeEditPort(editor, &mut self.pending_ui_actions);
        let carets = mirror::read_carets(&port);
        if carets != attached.carets {
            let selection =
                mirror::selection_from_carets(self.engine.text(), &carets, self.engine.mode());
            self.engine.set_selection(selection);
            attached.carets = carets;
        }
    }

    /// Show the engine's selection as the editor's carets.
    fn push_selection(&mut self, editor: &mut Gd<CodeEdit>) {
        let Some(attached) = &mut self.attached else {
            return;
        };
        let mut port = CodeEditPort(editor, &mut self.pending_ui_actions);
        mirror::push_selection(
            &mut port,
            self.engine.text(),
            self.engine.selection(),
            self.engine.mode(),
        );
        attached.carets = mirror::read_carets(&port);
    }

    fn apply_effects(&mut self, effects: Vec<Effect>, editor: &mut Gd<CodeEdit>) {
        self.operations += u32::try_from(effects.len()).unwrap_or(u32::MAX);
        let mut later = Vec::new();
        let edits = effects.iter().any(|e| matches!(e, Effect::Edit(_)));
        if let Some(attached) = &mut self.attached {
            let mut port = CodeEditPort(editor, &mut self.pending_ui_actions);
            if edits {
                crate::bridge::port::TextEditorPort::begin_complex_operation(&mut port);
            }
            for effect in effects {
                match effect {
                    Effect::Edit(cs) => mirror::apply_changes(&mut port, &mut attached.mirror, &cs),
                    other => later.push(other),
                }
            }
            if edits {
                crate::bridge::port::TextEditorPort::end_complex_operation(&mut port);
            }
            attached.version = editor.get_version();
        }
        self.push_selection(editor);

        let mut aligned = false;
        for effect in later {
            match effect {
                Effect::Edit(_) => {}
                Effect::SetClipboard(text) => GodotClipboard.write(&text),
                Effect::Message(kind, text) => {
                    self.message = match kind {
                        MessageKind::Info => StatusMessage::Info(text),
                        MessageKind::Error => StatusMessage::Error(text),
                    };
                }
                Effect::View(action) => aligned |= apply_view(action, editor),
                Effect::Host(action) => self.run_host_action(action, editor),
                Effect::Command { name, args } => self.run_command(&name, &args, editor),
                Effect::Shell(request) => self.run_shell(request, editor),
            }
        }
        if !aligned {
            editor.adjust_viewport_to_caret();
        }
    }

    /// Text changed outside a key, such as a find-and-replace or a file
    /// reload. Returns whether the engine had to catch up.
    pub(crate) fn reconcile_external_edit(&mut self, editor: &Gd<CodeEdit>) -> bool {
        let Some(attached) = &mut self.attached else {
            return false;
        };
        let text = editor.get_text().to_string();
        attached.version = editor.get_version();
        if text == attached.mirror.to_string() {
            return false;
        }
        self.engine.sync_text(&text);
        attached.mirror = Text::new(&text);
        true
    }

    /// The whole text was replaced (`CodeEdit.set_text`, a reload from
    /// disk). Godot drops its undo history then, and so does the engine:
    /// `u` must not bring back the text from before the reload.
    pub(crate) fn reconcile_text_set(&mut self, editor: &Gd<CodeEdit>) -> bool {
        let changed = self.reconcile_external_edit(editor);
        self.engine.clear_history();
        changed
    }

    /// The user moved the carets: a click, a drag, a Ctrl+click.
    pub(crate) fn import_carets(&mut self, editor: &mut Gd<CodeEdit>) {
        self.sync_from_editor(editor);
    }

    // ── Host requests ────────────────────────────────────────────────────

    fn execute(&mut self, request: &HostRequest, editor: &mut Gd<CodeEdit>) {
        let result = crate::host::execute(
            request,
            editor,
            &self.security_policy,
            &mut self.pending_ui_actions,
        );
        match result {
            HostResult::Success {
                message: Some(message),
                ..
            } => self.message = StatusMessage::Info(message),
            HostResult::Failure { error, .. } => self.message = StatusMessage::Error(error),
            // `:sh` output: the status bar has one line; all of it goes to Output.
            HostResult::Data { data, .. } => {
                let data = data.trim_end();
                if !data.is_empty() {
                    godot_print!("{data}");
                    let first = data.lines().next().unwrap_or_default();
                    let more = if data.lines().nth(1).is_some() {
                        " (more in Output)"
                    } else {
                        ""
                    };
                    self.message = StatusMessage::Info(format!("{first}{more}"));
                }
            }
            _ => {}
        }
        // A save or reload can change the text under the engine.
        self.reconcile_external_edit(editor);
    }

    fn run_registry_action(&mut self, name: &str) {
        self.pending_ui_actions
            .push(PendingUiAction::RunRegistryAction {
                name: String::from(name),
                count: 1,
            });
    }

    fn unsupported(&mut self, what: &str, verb: &str) {
        self.message = StatusMessage::Error(format!("{what} {verb} not available in Godot"));
    }

    fn run_host_action(&mut self, action: HostAction, editor: &mut Gd<CodeEdit>) {
        let shortcut = |name: &str| HostRequest::RunAction {
            name: name.to_owned(),
        };
        match action {
            HostAction::FilePicker | HostAction::FilePickerInCurrentDirectory => {
                self.execute(&shortcut("editor/quick_open"), editor);
            }
            HostAction::BufferPicker => self.execute(&shortcut("editor/quick_open_script"), editor),
            HostAction::SymbolPicker => {
                self.execute(&shortcut("script_text_editor/goto_function"), editor);
            }
            HostAction::GlobalSearch => {
                self.execute(&shortcut("script_editor/find_in_files"), editor)
            }
            HostAction::CommandPalette => self.execute(&shortcut("editor/command_palette"), editor),
            HostAction::FormatSelections => {
                self.execute(&shortcut("script_text_editor/auto_indent"), editor);
            }
            HostAction::GotoLastAccessedFile => {
                self.execute(&shortcut("script_editor/history_previous"), editor);
            }
            HostAction::Hover => self.execute(&HostRequest::ShowDocumentation, editor),
            HostAction::GotoDefinition
            | HostAction::GotoTypeDefinition
            | HostAction::GotoImplementation => {
                self.execute(&HostRequest::GotoDefinition, editor);
            }
            HostAction::NextBuffer => {
                self.execute(&HostRequest::BufferNext { count: 1 }, editor);
            }
            HostAction::PreviousBuffer => {
                self.execute(&HostRequest::BufferPrev { count: 1 }, editor);
            }
            HostAction::Completion => {
                let mut port = CodeEditPort(editor, &mut self.pending_ui_actions);
                port.request_code_completion(true);
            }
            HostAction::Window(window) => match window {
                WindowAction::Left => self.run_registry_action("godothelix.focus.left"),
                WindowAction::Right => self.run_registry_action("godothelix.focus.right"),
                WindowAction::Up => self.run_registry_action("godothelix.focus.up"),
                WindowAction::Down => self.run_registry_action("godothelix.focus.down"),
                WindowAction::Rotate => self.run_registry_action("godothelix.focus.cycle_next"),
                WindowAction::Close => self.execute(&shortcut("script_editor/close_file"), editor),
                _ => self.unsupported("Window splits", "are"),
            },
            HostAction::JumplistPicker => self.unsupported("The jumplist picker", "is"),
            HostAction::ChangedFilePicker => self.unsupported("The changed-file picker", "is"),
            HostAction::WorkspaceSymbolPicker => {
                self.unsupported("The workspace symbol picker", "is")
            }
            HostAction::DiagnosticsPicker | HostAction::WorkspaceDiagnosticsPicker => {
                self.unsupported("The diagnostics picker", "is");
            }
            HostAction::LastPicker => self.unsupported("Reopening the last picker", "is"),
            HostAction::RenameSymbol => self.unsupported("Rename symbol", "is"),
            HostAction::CodeAction => self.unsupported("Code actions", "are"),
            HostAction::SelectReferences | HostAction::GotoReference => {
                self.unsupported("Find references", "is");
            }
            HostAction::GotoFile => self.unsupported("Go to file (gf)", "is"),
            HostAction::GotoLastModifiedFile => self.unsupported("Go to last modified file", "is"),
            HostAction::NextDiagnostic
            | HostAction::PrevDiagnostic
            | HostAction::FirstDiagnostic
            | HostAction::LastDiagnostic => self.unsupported("Diagnostic navigation", "is"),
        }
    }

    /// A `:` command the engine handed over.
    fn run_command(&mut self, name: &str, args: &[String], editor: &mut Gd<CodeEdit>) {
        let path = args.first().cloned();
        let (base, force) = match name.strip_suffix('!') {
            Some(base) => (base, true),
            None => (name, false),
        };
        let request = match base {
            "w" | "write" => HostRequest::WriteFile { path, force },
            "wa" | "write-all" => HostRequest::WriteAll,
            "q" | "quit" => HostRequest::Quit { force },
            "wq" | "x" | "write-quit" => HostRequest::WriteQuit { force },
            "qa" | "quit-all" => HostRequest::QuitAll { force },
            "wqa" | "xa" | "write-quit-all" => HostRequest::WriteQuitAll,
            "o" | "open" | "e" | "edit" => match path {
                Some(path) => HostRequest::EditFile { path, force },
                None => {
                    self.message = StatusMessage::Error(":open needs a file".to_owned());
                    return;
                }
            },
            "bc" | "bclose" | "buffer-close" => HostRequest::CloseBuffer { force },
            "bn" | "bnext" | "buffer-next" => HostRequest::BufferNext { count: 1 },
            "bp" | "bprev" | "buffer-previous" => HostRequest::BufferPrev { count: 1 },
            "sh" | "run-shell-command" => HostRequest::Shell(args.join(" ")),
            "config-new" => {
                let path = crate::user_config::path::USER_PATH;
                if crate::user_config::read_file(path).is_some() && !force {
                    self.message = StatusMessage::Error(format!(
                        "{path} exists: use :config-new! to overwrite it"
                    ));
                    return;
                }
                self.message =
                    match crate::user_config::write_file(path, crate::user_config::EXAMPLE) {
                        Ok(()) => {
                            StatusMessage::Info(format!("Wrote {path}; :config-open to edit it"))
                        }
                        Err(e) => StatusMessage::Error(e),
                    };
                return;
            }
            "config-reload" => {
                self.pending_ui_actions.push(PendingUiAction::ReloadConfig);
                return;
            }
            "config-open" => HostRequest::EditFile {
                path: crate::user_config::path::USER_PATH.to_owned(),
                force: false,
            },
            "panelmap" => {
                self.pending_ui_actions
                    .push(PendingUiAction::PanelCommand(args.join(" ")));
                return;
            }
            _ => {
                let mut command = name.to_owned();
                for arg in args {
                    command.push(' ');
                    command.push_str(arg);
                }
                HostRequest::Command(command)
            }
        };
        self.execute(&request, editor);
    }

    fn run_shell(&mut self, request: ShellRequest, editor: &mut Gd<CodeEdit>) {
        if !crate::host::shell_allowed(&self.security_policy) {
            self.message = StatusMessage::Error(crate::host::SHELL_DISABLED.to_owned());
            return;
        }
        let outputs = request
            .inputs
            .iter()
            .map(|input| {
                let (output, success) = crate::host::run_shell_filter(input, &request.command);
                ShellOutput { output, success }
            })
            .collect();
        if request.kind == ShellKind::PipeTo {
            return;
        }
        let effects = self.engine.finish_shell(request.kind, outputs);
        self.apply_effects(effects, editor);
    }

    // ── UI ───────────────────────────────────────────────────────────────

    pub(crate) fn ui_snapshot(&mut self, _editor_id: InstanceId) -> UiSnapshot {
        let mode = self.mode();
        let text = self.engine.text();
        let primary = self.engine.selection().primary();
        // Godot's caret sits at a forward selection's exclusive end; the
        // block cursor belongs on the char before it.
        let visual_head = (self.engine.mode() != Mode::Insert && primary.len() > 1).then(|| {
            let (line, col) = text.line_col(primary.cursor());
            CharLineCol::new(
                i32::try_from(line).unwrap_or(0),
                i32::try_from(col).unwrap_or(0),
            )
        });
        let cmdline = self
            .engine
            .prompt()
            .map(|prompt| crate::types::CommandLineState {
                label: prompt.kind.label().to_owned(),
                input: prompt.input.clone(),
                cursor: prompt.cursor,
            });
        UiSnapshot {
            mode,
            cursor_style: CursorStyle::for_mode(mode),
            message: self.message.clone(),
            cmdline,
            recording_register: self.engine.recording_register(),
            visual_head,
            pending_keys: self.engine.pending_display(),
            cursor_count: self.engine.selection().len(),
        }
    }
}

fn indent_unit(use_spaces: bool, indent_size: usize) -> String {
    if use_spaces {
        " ".repeat(indent_size.max(1))
    } else {
        "\t".to_owned()
    }
}

/// Apply a view change. Returns whether it placed the view itself, so the
/// usual scroll-to-caret must not undo it.
fn apply_view(action: ViewAction, editor: &mut Gd<CodeEdit>) -> bool {
    let line = editor.get_caret_line();
    match action {
        ViewAction::AlignCenter => editor.center_viewport_to_caret(),
        ViewAction::AlignTop => editor.set_line_as_first_visible(line),
        ViewAction::AlignBottom => editor.set_line_as_last_visible(line),
        ViewAction::AlignMiddle => return false,
        ViewAction::ScrollLines(lines) => {
            let scroll = editor.get_v_scroll() + lines as f64;
            editor.set_v_scroll(scroll.max(0.0));
            editor.adjust_viewport_to_caret();
        }
    }
    true
}

//! Named commands, as keymaps and `config.toml` refer to them.

use super::engine::{
    CharArg, Effect, Engine, HostAction, InsertAt, Mode, PromptKind, ShellKind, ViewAction,
    WindowAction,
};
use super::movement::{self, Direction, WordTarget};
use super::selection::Range;
use super::textobject::ObjectKind;

const NO_TREE_SITTER: &str = "Syntax-tree commands need tree-sitter, which Godot does not provide";

impl Engine {
    /// Run the command `name` with count `n`. Returns `false` for a name
    /// the engine does not know.
    pub(super) fn run_named(&mut self, name: &str, n: usize, had_count: bool) -> bool {
        let select = self.mode == Mode::Select;
        if self.mode == Mode::Insert && self.insert_motion(name) {
            return true;
        }
        match name {
            "no_op" => {}

            // ── Movement ─────────────────────────────────────────────────
            "move_char_left" | "extend_char_left" => {
                let ext = name.starts_with("extend");
                self.move_all(|t, r| movement::horizontal(t, r, Direction::Backward, n, ext));
            }
            "move_char_right" | "extend_char_right" => {
                let ext = name.starts_with("extend");
                self.move_all(|t, r| movement::horizontal(t, r, Direction::Forward, n, ext));
            }
            "move_visual_line_down"
            | "move_line_down"
            | "extend_visual_line_down"
            | "extend_line_down" => {
                let ext = name.starts_with("extend");
                self.move_all(|t, r| movement::vertical(t, r, Direction::Forward, n, ext));
            }
            "move_visual_line_up" | "move_line_up" | "extend_visual_line_up" | "extend_line_up" => {
                let ext = name.starts_with("extend");
                self.move_all(|t, r| movement::vertical(t, r, Direction::Backward, n, ext));
            }
            "move_next_word_start" => self.word_motion(WordTarget::NextStart, n, false),
            "move_prev_word_start" => self.word_motion(WordTarget::PrevStart, n, false),
            "move_next_word_end" => self.word_motion(WordTarget::NextEnd, n, false),
            "move_next_long_word_start" => self.word_motion(WordTarget::NextLongStart, n, false),
            "move_prev_long_word_start" => self.word_motion(WordTarget::PrevLongStart, n, false),
            "move_next_long_word_end" => self.word_motion(WordTarget::NextLongEnd, n, false),
            "extend_next_word_start" => self.word_motion(WordTarget::NextStart, n, true),
            "extend_prev_word_start" => self.word_motion(WordTarget::PrevStart, n, true),
            "extend_next_word_end" => self.word_motion(WordTarget::NextEnd, n, true),
            "extend_next_long_word_start" => self.word_motion(WordTarget::NextLongStart, n, true),
            "extend_prev_long_word_start" => self.word_motion(WordTarget::PrevLongStart, n, true),
            "extend_next_long_word_end" => self.word_motion(WordTarget::NextLongEnd, n, true),
            "find_till_char"
            | "find_next_char"
            | "till_prev_char"
            | "find_prev_char"
            | "extend_till_char"
            | "extend_next_char"
            | "extend_till_prev_char"
            | "extend_prev_char" => {
                let dir = if matches!(
                    name,
                    "find_till_char" | "find_next_char" | "extend_till_char" | "extend_next_char"
                ) {
                    Direction::Forward
                } else {
                    Direction::Backward
                };
                let inclusive = !name.contains("till");
                let extend = name.starts_with("extend");
                self.await_char(
                    CharArg::Find {
                        dir,
                        inclusive,
                        extend,
                    },
                    had_count,
                    n,
                );
            }
            "goto_line" | "extend_to_line" => {
                let ext = name.starts_with("extend") || select;
                let line = if had_count {
                    n - 1
                } else {
                    self.text.line_count() - 1
                };
                self.goto_line(line, ext);
            }
            "repeat_last_motion" => self.repeat_last_motion(n),
            "goto_line_start" | "extend_to_line_start" => {
                self.goto_line_start(name.starts_with("extend") || select);
            }
            "goto_line_end" | "extend_to_line_end" | "goto_line_end_newline" => {
                self.goto_line_end(name.starts_with("extend") || select);
            }
            "goto_first_nonwhitespace" | "extend_to_first_nonwhitespace" => {
                let ext = name.starts_with("extend") || select;
                self.move_all(|t, r| {
                    r.put_cursor(t, t.first_non_whitespace(t.line_of(r.cursor())), ext)
                });
            }
            "page_up" => self.page(-1.0, n, select),
            "page_down" => self.page(1.0, n, select),
            "page_cursor_half_up" => self.page(-0.5, n, select),
            "page_cursor_half_down" => self.page(0.5, n, select),
            "jump_forward" => self.jump_forward(n),
            "jump_backward" => self.jump_backward(n),
            "save_selection" => {
                self.push_jump();
                self.info("Selection saved to jumplist");
            }

            // ── Changes ──────────────────────────────────────────────────
            "replace" => self.await_char(CharArg::Replace, had_count, n),
            "replace_with_yanked" => self.replace_with_yanked(n),
            "switch_case" => self.switch_case(|s| {
                s.chars()
                    .map(|c| {
                        if c.is_lowercase() {
                            c.to_uppercase().collect::<String>()
                        } else {
                            c.to_lowercase().collect()
                        }
                    })
                    .collect()
            }),
            "switch_to_lowercase" => self.switch_case(str::to_lowercase),
            "switch_to_uppercase" => self.switch_case(str::to_uppercase),
            "insert_mode" => self.enter_insert(InsertAt::SelectionStart),
            "append_mode" => self.enter_insert(InsertAt::SelectionEnd),
            "insert_at_line_start" => self.enter_insert(InsertAt::LineStart),
            "insert_at_line_end" => self.enter_insert(InsertAt::LineEnd),
            "open_below" => self.open_line(true, n),
            "open_above" => self.open_line(false, n),
            "repeat_last_insert" => self.repeat_insert(n),
            "undo" | "earlier" => self.undo(n),
            "redo" | "later" => self.redo(n),
            "yank" => self.yank(),
            "paste_after" => self.paste(false, n),
            "paste_before" => self.paste(true, n),
            "select_register" => self.await_char(CharArg::SelectRegister, had_count, n),
            "indent" => self.indent(n),
            "unindent" => self.unindent(n),
            "format_selections" => self.host(HostAction::FormatSelections),
            "delete_selection" => self.delete_selection(true),
            "delete_selection_noyank" => self.delete_selection(false),
            "change_selection" => self.change_selection(true),
            "change_selection_noyank" => self.change_selection(false),
            "increment" => self.increment(n as i64),
            "decrement" => self.increment(-(n as i64)),
            "record_macro" => self.toggle_macro_recording(),
            "replay_macro" => self.replay_macro(n),
            "shell_pipe" => self.open_prompt(PromptKind::Shell(ShellKind::Pipe)),
            "shell_pipe_to" => self.open_prompt(PromptKind::Shell(ShellKind::PipeTo)),
            "shell_insert_output" => self.open_prompt(PromptKind::Shell(ShellKind::InsertOutput)),
            "shell_append_output" => self.open_prompt(PromptKind::Shell(ShellKind::AppendOutput)),
            "shell_keep_pipe" => self.open_prompt(PromptKind::Shell(ShellKind::Keep)),

            // ── Selection manipulation ───────────────────────────────────
            "select_regex" => self.open_prompt(PromptKind::SelectRegex),
            "split_selection" => self.open_prompt(PromptKind::Split),
            "split_selection_on_newline" => self.split_on_newline(),
            "merge_selections" => self.merge_selections(),
            "merge_consecutive_selections" => self.merge_consecutive_selections(),
            "align_selections" => self.align_selections(),
            "trim_selections" => self.trim_selections(),
            "collapse_selection" => self.move_all(|t, r| Range::point(t, r.cursor())),
            "flip_selections" => self.move_all(|_, r| r.flip()),
            "ensure_selections_forward" => self.move_all(|_, r| r.forward()),
            "keep_primary_selection" => self.selection = self.selection.keep_primary(),
            "remove_primary_selection" => {
                self.selection = self.selection.remove(self.selection.primary_index());
            }
            "copy_selection_on_next_line" => self.copy_selection_on_line(Direction::Forward, n),
            "copy_selection_on_prev_line" => self.copy_selection_on_line(Direction::Backward, n),
            "rotate_selections_backward" => self.rotate_primary(Direction::Backward, n),
            "rotate_selections_forward" => self.rotate_primary(Direction::Forward, n),
            "rotate_selection_contents_backward" => self.rotate_contents(Direction::Backward),
            "rotate_selection_contents_forward" => self.rotate_contents(Direction::Forward),
            "select_all" => {
                self.push_jump();
                self.selection =
                    super::selection::Selection::single(Range::new(0, self.text.len()));
            }
            "extend_line_below" => self.extend_line_below(n),
            "extend_to_line_bounds" => self.extend_to_line_bounds(),
            "shrink_to_line_bounds" => self.shrink_to_line_bounds(),
            "join_selections" => self.join_selections(false),
            "join_selections_space" => self.join_selections(true),
            "keep_selections" => self.open_prompt(PromptKind::Keep { remove: false }),
            "remove_selections" => self.open_prompt(PromptKind::Keep { remove: true }),
            "toggle_comments" | "toggle_block_comments" | "toggle_line_comments" => {
                self.toggle_comments();
            }
            "expand_selection" => self.expand_selection(),
            "shrink_selection" => self.shrink_selection(),
            "select_prev_sibling"
            | "select_next_sibling"
            | "select_all_siblings"
            | "select_all_children"
            | "move_parent_node_end"
            | "move_parent_node_start"
            | "goto_next_function"
            | "goto_prev_function"
            | "goto_next_class"
            | "goto_prev_class"
            | "goto_next_parameter"
            | "goto_prev_parameter"
            | "goto_next_comment"
            | "goto_prev_comment"
            | "goto_next_test"
            | "goto_prev_test" => self.error(NO_TREE_SITTER),

            // ── Search ───────────────────────────────────────────────────
            "search" => self.open_prompt(PromptKind::Search { backward: false }),
            "rsearch" => self.open_prompt(PromptKind::Search { backward: true }),
            "search_next" | "extend_search_next" => {
                let add = name.starts_with("extend") || select;
                self.search_next(Direction::Forward, n, add);
            }
            "search_prev" | "extend_search_prev" => {
                let add = name.starts_with("extend") || select;
                self.search_next(Direction::Backward, n, add);
            }
            "search_selection_detect_word_boundaries" => self.search_selection(true),
            "search_selection" => self.search_selection(false),

            // ── Modes ────────────────────────────────────────────────────
            "normal_mode" => match self.mode {
                Mode::Insert => self.exit_insert(),
                Mode::Select => self.mode = Mode::Normal,
                Mode::Normal => self.register = None,
            },
            "select_mode" => self.mode = Mode::Select,
            "exit_select_mode" => self.mode = Mode::Normal,
            "command_mode" => self.open_prompt(PromptKind::Command),

            // ── Goto ─────────────────────────────────────────────────────
            "goto_file_start" | "extend_to_file_start" => {
                let ext = name.starts_with("extend") || select;
                self.goto_line(if had_count { n - 1 } else { 0 }, ext);
            }
            "goto_column" | "extend_to_column" => {
                let ext = name.starts_with("extend") || select;
                let col = if had_count { n - 1 } else { 0 };
                self.move_all(|t, r| {
                    let line = t.line_of(r.cursor());
                    r.put_cursor(t, t.pos_at(line, col), ext)
                });
            }
            "goto_last_line" | "extend_to_last_line" => {
                let ext = name.starts_with("extend") || select;
                self.push_jump();
                let pos = self.text.line_start(self.text.line_count() - 1);
                self.goto_pos(pos, ext);
            }
            "goto_window_top" => self.goto_line(self.viewport.first_line, select),
            "goto_window_center" => {
                self.goto_line(self.viewport.first_line + self.viewport.height / 2, select);
            }
            "goto_window_bottom" => self.goto_line(
                (self.viewport.first_line + self.viewport.height).saturating_sub(1),
                select,
            ),
            "goto_last_modification" => {
                if let Some(pos) = self.last_modification {
                    self.goto_pos(pos.min(self.text.len()), select);
                }
            }
            "goto_word" => self.error("Jump labels (gw) are not supported"),
            "goto_file" => self.host(HostAction::GotoFile),
            "goto_definition" => self.host(HostAction::GotoDefinition),
            "goto_type_definition" => self.host(HostAction::GotoTypeDefinition),
            "goto_reference" => self.host(HostAction::GotoReference),
            "goto_implementation" => self.host(HostAction::GotoImplementation),
            "goto_last_accessed_file" => self.host(HostAction::GotoLastAccessedFile),
            "goto_last_modified_file" => self.host(HostAction::GotoLastModifiedFile),
            "goto_next_buffer" => self.host(HostAction::NextBuffer),
            "goto_previous_buffer" => self.host(HostAction::PreviousBuffer),

            // ── Match ────────────────────────────────────────────────────
            "match_brackets" => {
                self.move_all(
                    |t, r| match super::textobject::matching_bracket(t, r.cursor()) {
                        Some(pos) => r.put_cursor(t, pos, select),
                        None => r,
                    },
                )
            }
            "surround_add" => self.await_char(CharArg::SurroundAdd, had_count, n),
            "surround_replace" => self.await_char(CharArg::SurroundReplaceFrom, had_count, n),
            "surround_delete" => self.await_char(CharArg::SurroundDelete, had_count, n),
            "select_textobject_around" => {
                self.await_char(CharArg::TextObject(ObjectKind::Around), had_count, n);
            }
            "select_textobject_inner" => {
                self.await_char(CharArg::TextObject(ObjectKind::Inside), had_count, n);
            }

            // ── View ─────────────────────────────────────────────────────
            "align_view_center" => self.effects.push(Effect::View(ViewAction::AlignCenter)),
            "align_view_top" => self.effects.push(Effect::View(ViewAction::AlignTop)),
            "align_view_bottom" => self.effects.push(Effect::View(ViewAction::AlignBottom)),
            "align_view_middle" => self.effects.push(Effect::View(ViewAction::AlignMiddle)),
            "scroll_down" => self
                .effects
                .push(Effect::View(ViewAction::ScrollLines(n as isize))),
            "scroll_up" => self
                .effects
                .push(Effect::View(ViewAction::ScrollLines(-(n as isize)))),

            // ── Window ───────────────────────────────────────────────────
            "rotate_view" => self.window(WindowAction::Rotate),
            "vsplit" => self.window(WindowAction::VSplit),
            "hsplit" => self.window(WindowAction::HSplit),
            "goto_file_hsplit" => self.window(WindowAction::GotoFileHSplit),
            "goto_file_vsplit" => self.window(WindowAction::GotoFileVSplit),
            "jump_view_left" => self.window(WindowAction::Left),
            "jump_view_down" => self.window(WindowAction::Down),
            "jump_view_up" => self.window(WindowAction::Up),
            "jump_view_right" => self.window(WindowAction::Right),
            "wclose" => self.window(WindowAction::Close),
            "wonly" => self.window(WindowAction::Only),
            "swap_view_left" => self.window(WindowAction::SwapLeft),
            "swap_view_down" => self.window(WindowAction::SwapDown),
            "swap_view_up" => self.window(WindowAction::SwapUp),
            "swap_view_right" => self.window(WindowAction::SwapRight),

            // ── Space ────────────────────────────────────────────────────
            "file_picker" => self.host(HostAction::FilePicker),
            "file_picker_in_current_directory" => {
                self.host(HostAction::FilePickerInCurrentDirectory);
            }
            "buffer_picker" => self.host(HostAction::BufferPicker),
            "jumplist_picker" => self.host(HostAction::JumplistPicker),
            "changed_file_picker" => self.host(HostAction::ChangedFilePicker),
            "hover" => self.host(HostAction::Hover),
            "symbol_picker" => self.host(HostAction::SymbolPicker),
            "workspace_symbol_picker" => self.host(HostAction::WorkspaceSymbolPicker),
            "diagnostics_picker" => self.host(HostAction::DiagnosticsPicker),
            "workspace_diagnostics_picker" => self.host(HostAction::WorkspaceDiagnosticsPicker),
            "rename_symbol" => self.host(HostAction::RenameSymbol),
            "code_action" => self.host(HostAction::CodeAction),
            "select_references_to_symbol_under_cursor" => self.host(HostAction::SelectReferences),
            "last_picker" => self.host(HostAction::LastPicker),
            "global_search" => self.host(HostAction::GlobalSearch),
            "command_palette" => self.host(HostAction::CommandPalette),
            "paste_clipboard_after" => self.paste_from('+', false, n),
            "paste_clipboard_before" => self.paste_from('+', true, n),
            "yank_to_clipboard" => self.yank_to('+', false),
            "yank_main_selection_to_clipboard" => self.yank_to('+', true),
            "replace_selections_with_clipboard" => self.replace_with_register('+', n),

            // ── Unimpaired ───────────────────────────────────────────────
            "goto_next_diag" => self.host(HostAction::NextDiagnostic),
            "goto_prev_diag" => self.host(HostAction::PrevDiagnostic),
            "goto_first_diag" => self.host(HostAction::FirstDiagnostic),
            "goto_last_diag" => self.host(HostAction::LastDiagnostic),
            "goto_next_paragraph" => self.paragraph(Direction::Forward, n),
            "goto_prev_paragraph" => self.paragraph(Direction::Backward, n),
            "goto_next_change" | "goto_prev_change" | "goto_first_change" | "goto_last_change" => {
                self.error("Change navigation is not supported");
            }
            "add_newline_below" => self.add_newlines(Direction::Forward, n),
            "add_newline_above" => self.add_newlines(Direction::Backward, n),

            // ── Insert mode ──────────────────────────────────────────────
            "commit_undo_checkpoint" => {
                self.commit_change();
                if self.mode == Mode::Insert {
                    self.begin_change();
                }
            }
            "completion" => self.host(HostAction::Completion),
            "insert_register" => self.pending = Some(CharArg::InsertRegister),
            "delete_word_backward" => self.delete_word_backward(),
            "delete_word_forward" => self.delete_word_forward(),
            "kill_to_line_start" => self.kill_to_line_start(),
            "kill_to_line_end" => self.kill_to_line_end(),
            "delete_char_backward" => self.delete_char(Direction::Backward),
            "delete_char_forward" => self.delete_char(Direction::Forward),
            "insert_newline" => self.insert_newline(),
            "insert_tab" => {
                let unit = self.options.indent_unit.clone();
                self.insert_text(&unit);
            }

            _ => return false,
        }
        true
    }

    /// In Insert mode the motions move the insertion points.
    fn insert_motion(&mut self, name: &str) -> bool {
        let height = self.viewport.height.max(1);
        match name {
            "move_char_left" | "extend_char_left" => self.insert_move(|_, p| p.saturating_sub(1)),
            "move_char_right" | "extend_char_right" => {
                self.insert_move(|t, p| (p + 1).min(t.len()));
            }
            "move_visual_line_up" | "move_line_up" => self.insert_move(|t, p| {
                let (line, col) = t.line_col(p);
                if line == 0 {
                    p
                } else {
                    t.pos_at(line - 1, col)
                }
            }),
            "move_visual_line_down" | "move_line_down" => self.insert_move(|t, p| {
                let (line, col) = t.line_col(p);
                t.pos_at(line + 1, col)
            }),
            "goto_line_start" => self.insert_move(|t, p| t.line_start(t.line_of(p))),
            "goto_line_end" | "goto_line_end_newline" => {
                self.insert_move(|t, p| t.line_end(t.line_of(p)));
            }
            "page_up" | "page_down" => {
                let down = name == "page_down";
                self.insert_move(|t, p| {
                    let (line, col) = t.line_col(p);
                    let line = if down {
                        line + height
                    } else {
                        line.saturating_sub(height)
                    };
                    t.pos_at(line, col)
                });
            }
            _ => return false,
        }
        true
    }

    /// Wait for the char a command such as `f` or `r` takes.
    fn await_char(&mut self, arg: CharArg, had_count: bool, n: usize) {
        self.count = had_count.then_some(n);
        self.pending = Some(arg);
    }

    fn window(&mut self, action: WindowAction) {
        self.host(HostAction::Window(action));
    }
}

#[cfg(test)]
mod tests {
    use super::super::keymap::COMMANDS;
    use super::*;

    #[test]
    fn every_listed_command_runs_in_every_mode() {
        for name in COMMANDS {
            for mode in [Mode::Normal, Mode::Select, Mode::Insert] {
                let mut engine = Engine::new("foo (bar)\nbaz\n");
                engine.mode = mode;
                assert!(
                    engine.run_named(name, 1, false),
                    "{name} is listed but not run"
                );
            }
        }
        let mut engine = Engine::new("x");
        assert!(!engine.run_named("fly", 1, false));
    }
}

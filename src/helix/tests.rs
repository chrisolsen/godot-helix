//! End-to-end tests: key sequences in, text and selections out.
//!
//! Every run also replays the engine's `Edit` effects onto a separate copy of
//! the starting text and checks it ends up identical, which is what the
//! Godot host relies on to mirror the buffer.

use super::changes::ChangeSet;
use super::engine::{Effect, Engine, HostAction, Mode, ShellKind, ShellOutput};
use super::key::parse_keys;
use super::selection::Selection;
use super::text::Text;

struct Run {
    engine: Engine,
    mirror: Text,
    effects: Vec<Effect>,
}

impl Run {
    fn new(text: &str, cursor: usize) -> Self {
        let mut engine = Engine::new(text);
        let sel = Selection::point(engine.text(), cursor);
        engine.set_selection(sel);
        Self {
            engine,
            mirror: Text::new(text),
            effects: Vec::new(),
        }
    }

    fn keys(&mut self, keys: &str) -> &mut Self {
        for key in parse_keys(keys) {
            let effects = self.engine.process_key(key);
            self.absorb(effects);
        }
        self
    }

    fn absorb(&mut self, effects: Vec<Effect>) {
        for effect in &effects {
            if let Effect::Edit(cs) = effect {
                apply(cs, &mut self.mirror);
            }
        }
        assert_eq!(
            self.mirror.to_string(),
            self.engine.text().to_string(),
            "edit effects must reproduce the engine's text"
        );
        self.effects.extend(effects);
    }

    fn text(&self) -> String {
        self.engine.text().to_string()
    }

    /// The selected text of every range.
    fn sel(&self) -> Vec<String> {
        let t = self.engine.text();
        self.engine
            .selection()
            .ranges()
            .iter()
            .map(|r| t.slice(r.from(), r.to()))
            .collect()
    }

    fn primary(&self) -> (usize, usize) {
        let r = self.engine.selection().primary();
        (r.anchor, r.head)
    }

    fn cursor_line_col(&self) -> (usize, usize) {
        let r = self.engine.selection().primary();
        self.engine.text().line_col(r.cursor())
    }
}

fn apply(cs: &ChangeSet, text: &mut Text) {
    cs.apply(text);
}

fn run(text: &str, cursor: usize, keys: &str) -> Run {
    let mut r = Run::new(text, cursor);
    r.keys(keys);
    r
}

// ── Movement and selection ───────────────────────────────────────────────

#[test]
fn word_then_delete() {
    let r = run("foo bar baz", 0, "wd");
    assert_eq!(r.text(), "bar baz");
    assert_eq!(r.sel(), vec!["b"]);
}

#[test]
fn counts_repeat_motions() {
    let r = run("a b c d", 0, "2w");
    assert_eq!(r.sel(), vec!["b "]);
    let r = run("1\n2\n3\n4\n", 0, "3j");
    assert_eq!(r.cursor_line_col(), (3, 0));
}

#[test]
fn x_selects_lines_and_extends() {
    let r = run("one\ntwo\nthree\n", 1, "x");
    assert_eq!(r.sel(), vec!["one\n"]);
    let r = run("one\ntwo\nthree\n", 1, "xx");
    assert_eq!(r.sel(), vec!["one\ntwo\n"]);
    let r = run("one\ntwo\nthree\n", 1, "2xd");
    assert_eq!(r.text(), "three\n");
}

#[test]
fn select_mode_extends_motions() {
    let r = run("hello world", 0, "vll");
    assert_eq!(r.sel(), vec!["hel"]);
    assert_eq!(r.engine.mode(), Mode::Select);
    let r = run("hello world", 0, "vw<esc>");
    assert_eq!(r.sel(), vec!["hello "]);
    assert_eq!(r.engine.mode(), Mode::Normal);
}

#[test]
fn find_and_till_and_repeat() {
    let r = run("f(a, b) + g(c)", 0, "f)");
    assert_eq!(r.sel(), vec!["f(a, b)"]);
    let r = run("f(a, b) + g(c)", 0, "t)");
    assert_eq!(r.sel(), vec!["f(a, b"]);
    let r = run("a,b,c,d", 0, "f,<A-.>");
    assert_eq!(r.sel(), vec![",b,"]);
}

#[test]
fn goto_mode() {
    let src = "  one\ntwo\nthree";
    assert_eq!(run(src, 8, "gg").cursor_line_col(), (0, 2));
    assert_eq!(run(src, 0, "ge").cursor_line_col(), (2, 0));
    assert_eq!(run(src, 0, "gl").cursor_line_col(), (0, 4));
    assert_eq!(run(src, 4, "gh").cursor_line_col(), (0, 0));
    assert_eq!(run(src, 4, "gs").cursor_line_col(), (0, 2));
    assert_eq!(run(src, 0, "2G").cursor_line_col(), (1, 0));
    assert_eq!(run(src, 0, "3gg").cursor_line_col(), (2, 0));
    assert_eq!(run(src, 0, "G").cursor_line_col(), (2, 0));
}

#[test]
fn collapse_flip_and_keep_primary() {
    let r = run("hello world", 0, "w;");
    assert_eq!(r.sel(), vec![" "]);
    let r = run("hello world", 0, "w<A-;>");
    assert_eq!(r.primary(), (6, 0));
    let r = run("a a a", 0, "%sa<ret>,");
    assert_eq!(r.sel(), vec!["a"]);
}

#[test]
fn select_regex_split_keep() {
    let r = run("foo boo bar", 0, "%so<ret>");
    assert_eq!(r.sel(), vec!["o", "o", "o", "o"]);
    let r = run("a, b, c", 0, "%S, <ret>");
    assert_eq!(r.sel(), vec!["a", "b", "c"]);
    let r = run("ab\ncd\nae\n", 0, "%<A-s>Ka<ret>");
    assert_eq!(r.sel(), vec!["ab", "ae"]);
    let r = run("ab\ncd\nae\n", 0, "%<A-s><A-K>a<ret>");
    assert_eq!(r.sel(), vec!["cd"]);
}

#[test]
fn split_merge_trim() {
    let r = run("a\nb\nc", 0, "%<A-s>");
    assert_eq!(r.sel(), vec!["a", "b", "c"]);
    let r = run("a\nb\nc", 0, "%<A-s><A-minus>");
    assert_eq!(r.sel(), vec!["a\nb\nc"]);
    let r = run("  hi  ", 0, "%_");
    assert_eq!(r.sel(), vec!["hi"]);
}

#[test]
fn copy_selection_to_next_lines() {
    let r = run("abc\nabc\nx\nabc", 1, "CC");
    assert_eq!(r.engine.selection().len(), 3);
    let r = run("abc\nabc\nabc", 1, "Ci-<esc>");
    assert_eq!(r.text(), "a-bc\na-bc\nabc");
}

#[test]
fn rotate_primary_and_contents() {
    let r = run("a b c", 0, "%s\\w<ret>)");
    assert_eq!(r.engine.selection().primary_index(), 1);
    let r = run("a b c", 0, "%s\\w<ret>(");
    assert_eq!(r.engine.selection().primary_index(), 2);
    let r = run("a b c", 0, "%s\\w<ret><A-)>");
    assert_eq!(r.text(), "c a b");
}

#[test]
fn text_objects() {
    let r = run("call(a, (b), c)", 6, "mi(");
    assert_eq!(r.sel(), vec!["a, (b), c"]);
    let r = run("x = \"hi\"", 5, "ma\"");
    assert_eq!(r.sel(), vec!["\"hi\""]);
    let r = run("foo bar", 5, "miw");
    assert_eq!(r.sel(), vec!["bar"]);
    let r = run("(a [b] c)", 4, "mim");
    assert_eq!(r.sel(), vec!["b"]);
    let r = run("(a [b] c)", 0, "mm");
    assert_eq!(r.primary(), (8, 9));
}

#[test]
fn expand_and_shrink_selection() {
    // A cursor on `b` already is the inside of `[b]`.
    let r = run("f(a, [b])", 6, "<A-o>");
    assert_eq!(r.sel(), vec!["[b]"]);
    let r = run("f(a, [b])", 6, "<A-o><A-o>");
    assert_eq!(r.sel(), vec!["a, [b]"]);
    let r = run("f(a, [b])", 6, "<A-o><A-o><A-o>");
    assert_eq!(r.sel(), vec!["(a, [b])"]);
    let r = run("f(a, [b])", 6, "<A-o><A-o><A-i>");
    assert_eq!(r.sel(), vec!["[b]"]);
}

// ── Editing ──────────────────────────────────────────────────────────────

#[test]
fn insert_and_append() {
    let r = run("world", 0, "ihello <esc>");
    assert_eq!(r.text(), "hello world");
    assert_eq!(r.engine.mode(), Mode::Normal);
    assert_eq!(r.sel(), vec!["w"]);
    let r = run("foo", 0, "ex<esc>");
    assert_eq!(r.text(), "foo");
    let r = run("foo", 0, "eabar<esc>");
    assert_eq!(r.text(), "foobar");
    assert_eq!(r.sel(), vec!["foobar"]);
    let r = run("  foo\n", 4, "I-<esc>A!<esc>");
    assert_eq!(r.text(), "  -foo!\n");
}

#[test]
fn change_word_and_line() {
    let r = run("foo bar", 0, "ecbaz<esc>");
    assert_eq!(r.text(), "baz bar");
    let r = run("one\ntwo\n", 0, "xcnew<esc>");
    assert_eq!(r.text(), "new\ntwo\n");
}

#[test]
fn open_lines_with_auto_indent() {
    let r = run("if x:\n\tpass", 0, "oprint()<esc>");
    assert_eq!(r.text(), "if x:\n\tprint()\n\tpass");
    let r = run("\tpass", 2, "Ofoo<esc>");
    assert_eq!(r.text(), "\tfoo\n\tpass");
    let r = run("func f():", 0, "A<ret>pass<esc>");
    assert_eq!(r.text(), "func f():\n\tpass");
}

#[test]
fn insert_mode_deletes() {
    let r = run("foo bar", 7, "a<C-w><esc>");
    assert_eq!(r.text(), "foo ");
    let r = run("foo bar", 0, "gla<backspace><backspace><esc>");
    assert_eq!(r.text(), "foo b");
    let r = run("foo bar", 0, "i<del><esc>");
    assert_eq!(r.text(), "oo bar");
    let r = run("foo bar", 4, "i<C-u><esc>");
    assert_eq!(r.text(), "bar");
    let r = run("foo bar", 3, "i<C-k><esc>");
    assert_eq!(r.text(), "foo");
}

#[test]
fn undo_redo_and_insert_is_one_step() {
    let mut r = run("foo bar", 0, "wd");
    r.keys("u");
    assert_eq!(r.text(), "foo bar");
    assert_eq!(r.sel(), vec!["foo "]);
    r.keys("U");
    assert_eq!(r.text(), "bar");
    let r = run("x", 0, "ihello<esc>u");
    assert_eq!(r.text(), "x");
    let r = run("x", 0, "ia<C-s>b<esc>u");
    assert_eq!(r.text(), "ax");
    let r = run("foo bar", 0, "ecbaz<esc>u");
    assert_eq!(r.text(), "foo bar");
}

#[test]
fn yank_and_paste() {
    let r = run("foo bar", 0, "wyp");
    assert_eq!(r.text(), "foo foo bar");
    assert_eq!(r.sel(), vec!["foo "]);
    let r = run("foo bar", 0, "wyP");
    assert_eq!(r.text(), "foo foo bar");
    let r = run("a\nb\n", 0, "xyp");
    assert_eq!(r.text(), "a\na\nb\n");
    // The last line has no newline, so its yank is not line-wise.
    let r = run("a\nb", 2, "xyp");
    assert_eq!(r.text(), "a\nbb");
    let r = run("a\nb\n", 2, "xyp");
    assert_eq!(r.text(), "a\nb\nb\n");
    let r = run("a\nb\n", 2, "xyP");
    assert_eq!(r.text(), "a\nb\nb\n");
    let r = run("foo bar", 0, "wy3P");
    assert_eq!(r.text(), "foo foo foo foo bar");
}

#[test]
fn registers_and_replace_with_yanked() {
    let r = run("foo bar", 0, "e\"ay;gl\"ap");
    assert_eq!(r.text(), "foo barfoo");
    let r = run("foo bar", 0, "eywwR");
    assert_eq!(r.text(), "foo foo");
    let r = run("foo bar", 0, "e<A-d>");
    assert_eq!(r.text(), " bar");
    let r = run("foo bar", 0, "ed\"_dp");
    assert_eq!(r.text(), "bfooar");
}

#[test]
fn replace_and_case() {
    let r = run("hello", 0, "eri");
    assert_eq!(r.text(), "iiiii");
    let r = run("Hello", 0, "e~");
    assert_eq!(r.text(), "hELLO");
    let r = run("Hello", 0, "e`");
    assert_eq!(r.text(), "hello");
    let r = run("Hello", 0, "e<A-`>");
    assert_eq!(r.text(), "HELLO");
}

#[test]
fn indent_unindent_join_comment() {
    let r = run("a\n\nb", 0, "%>");
    assert_eq!(r.text(), "\ta\n\n\tb");
    let r = run("\t\ta\n    b", 0, "%<lt>");
    assert_eq!(r.text(), "\ta\nb");
    let r = run("a  \n   b\nc", 0, "J");
    assert_eq!(r.text(), "a b\nc");
    let r = run("a\nb\nc", 0, "%J");
    assert_eq!(r.text(), "a b c");
    let r = run("a\nb", 0, "<A-J>");
    assert_eq!(r.sel(), vec![" "]);
    let r = run("\tfoo\n\t\tbar\n", 0, "%<C-c>");
    assert_eq!(r.text(), "\t# foo\n\t# \tbar\n");
    let r = run("\t# foo\n\t# \tbar\n", 0, "%<C-c>");
    assert_eq!(r.text(), "\tfoo\n\t\tbar\n");
}

#[test]
fn increment_numbers() {
    assert_eq!(run("x = 41", 0, "<C-a>").text(), "x = 42");
    assert_eq!(run("x = 41", 0, "5<C-x>").text(), "x = 36");
    assert_eq!(run("x = -1", 0, "2<C-a>").text(), "x = 1");
    assert_eq!(run("a-1", 0, "<C-a>").text(), "a-2");
    let r = run("1 2 3", 0, "%s\\d<ret><C-a>");
    assert_eq!(r.text(), "2 3 4");
}

#[test]
fn surround() {
    let r = run("foo bar", 0, "ems(");
    assert_eq!(r.text(), "(foo) bar");
    assert_eq!(r.sel(), vec!["(foo)"]);
    let r = run("x = (a + b)", 6, "md(");
    assert_eq!(r.text(), "x = a + b");
    let r = run("x = (a + b)", 6, "mr([");
    assert_eq!(r.text(), "x = [a + b]");
    let r = run("x = 'a'", 5, "mr'\"");
    assert_eq!(r.text(), "x = \"a\"");
}

#[test]
fn align_columns() {
    let r = run("a = 1\nbbb = 2", 0, "%s=<ret>&");
    assert_eq!(r.text(), "a   = 1\nbbb = 2");
}

#[test]
fn multi_cursor_change() {
    let r = run("foo boo", 0, "%soo<ret>c0<esc>");
    assert_eq!(r.text(), "f0 b0");
    let r = run("a\nb\nc", 0, "%<A-s>i- <esc>");
    assert_eq!(r.text(), "- a\n- b\n- c");
}

#[test]
fn add_newlines_unimpaired() {
    let r = run("a\nb", 0, "]<space>");
    assert_eq!(r.text(), "a\n\nb");
    assert_eq!(r.sel(), vec!["a"]);
    let r = run("a\nb", 2, "[<space>");
    assert_eq!(r.text(), "a\n\nb");
    assert_eq!(r.sel(), vec!["b"]);
}

#[test]
fn paragraph_motion() {
    // `]p` selects to the next paragraph's start, blank lines included.
    let r = run("a\nb\n\nc\nd", 0, "]p");
    assert_eq!(r.sel(), vec!["a\nb\n\n"]);
    let r = run("a\nb\n\nc\nd", 8, "[p");
    assert_eq!(r.cursor_line_col(), (3, 0));
}

// ── Search ───────────────────────────────────────────────────────────────

#[test]
fn search_and_next() {
    let r = run("foo bar foo bar", 0, "/bar<ret>");
    assert_eq!(r.primary(), (4, 7));
    let r = run("foo bar foo bar", 0, "/bar<ret>n");
    assert_eq!(r.primary(), (12, 15));
    let r = run("foo bar foo bar", 0, "/bar<ret>nn");
    assert_eq!(r.primary(), (4, 7));
    assert!(r
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Message(_, m) if m.contains("Wrapped"))));
    let r = run("foo bar foo bar", 14, "?foo<ret>");
    assert_eq!(r.primary(), (8, 11));
    let r = run("foo bar foo bar", 0, "/bar<ret>vn");
    assert_eq!(r.sel(), vec!["bar", "bar"]);
}

#[test]
fn search_previews_and_cancel_restores() {
    let mut r = Run::new("abc xyz", 0);
    r.keys("/xy");
    assert_eq!(r.primary(), (4, 6));
    r.keys("<esc>");
    assert_eq!(r.primary(), (0, 1));
}

#[test]
fn search_is_smart_case() {
    let r = run("Foo foo", 1, "/foo<ret>");
    assert_eq!(r.primary(), (4, 7));
    let r = run("foo Foo", 1, "/Foo<ret>");
    assert_eq!(r.primary(), (4, 7));
    let r = run("foo Foo", 1, "/foo<ret>n");
    assert_eq!(r.primary(), (0, 3));
}

#[test]
fn star_uses_selection() {
    let r = run("foo food foo", 0, "miw*n");
    assert_eq!(r.primary(), (9, 12));
    let r = run("foo food foo", 0, "miw<A-*>n");
    assert_eq!(r.primary(), (4, 7));
}

// ── Command line, pickers and host requests ──────────────────────────────

#[test]
fn command_line_goto_and_forward() {
    let r = run("a\nb\nc", 0, ":3<ret>");
    assert_eq!(r.cursor_line_col(), (2, 0));
    let r = run("a", 0, ":w<ret>");
    assert!(r.effects.contains(&Effect::Command {
        name: "w".into(),
        args: vec![]
    }));
    let r = run("a", 0, ":run main.tscn<ret>");
    assert!(r.effects.contains(&Effect::Command {
        name: "run".into(),
        args: vec!["main.tscn".into()]
    }));
}

#[test]
fn prompt_editing_and_history() {
    let r = run("a\nb\nc", 0, ":3x<backspace><ret>:<up><ret>");
    assert_eq!(r.cursor_line_col(), (2, 0));
    let mut r = Run::new("a", 0);
    r.keys(":<backspace>");
    assert!(r.engine.prompt().is_none());
    let mut r = Run::new("abc", 0);
    r.keys(":foo bar<C-w>");
    assert_eq!(r.engine.prompt().map(|p| p.input.as_str()), Some("foo "));
}

#[test]
fn space_mode_and_clipboard() {
    let r = run("foo bar", 0, "w<space>y");
    assert!(r.effects.contains(&Effect::SetClipboard("foo ".into())));
    let mut r = Run::new("x", 0);
    r.engine.set_clipboard(Some("clip".into()));
    r.keys("<space>p");
    assert_eq!(r.text(), "xclip");
    let r = run("x", 0, "<space>f");
    assert!(r.effects.contains(&Effect::Host(HostAction::FilePicker)));
    let r = run("x", 0, "gd");
    assert!(r
        .effects
        .contains(&Effect::Host(HostAction::GotoDefinition)));
}

#[test]
fn shell_pipe_round_trip() {
    let mut r = run("b\na", 0, "%|sort<ret>");
    let request = r
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::Shell(req) => Some(req.clone()),
            _ => None,
        })
        .expect("shell request");
    assert_eq!(request.kind, ShellKind::Pipe);
    assert_eq!(request.inputs, vec!["b\na"]);
    let effects = r.engine.finish_shell(
        ShellKind::Pipe,
        vec![ShellOutput {
            output: "a\nb\n".into(),
            success: true,
        }],
    );
    r.absorb(effects);
    assert_eq!(r.text(), "a\nb");
}

// ── Repeat, macros, jumplist, view ───────────────────────────────────────

#[test]
fn dot_repeats_last_insert() {
    let r = run("a\nb", 0, "ix<esc>jgh.");
    assert_eq!(r.text(), "xa\nxb");
    let r = run("foo bar", 0, "ec1<esc>w.");
    assert_eq!(r.text(), "1 1");
}

#[test]
fn macros_record_and_replay() {
    let r = run("a\nb\nc", 0, "QI- <esc>jQq");
    assert_eq!(r.text(), "- a\n- b\nc");
    let r = run("a\nb\nc\nd", 0, "QI- <esc>jQ2q");
    assert_eq!(r.text(), "- a\n- b\n- c\nd");
    let r = run("a\nb", 0, "\"wQA;<esc>jQ\"wq");
    assert_eq!(r.text(), "a;\nb;");
}

#[test]
fn jumplist() {
    let mut r = run("a\nb\nc", 0, "ge");
    assert_eq!(r.cursor_line_col(), (2, 0));
    r.keys("<C-o>");
    assert_eq!(r.cursor_line_col(), (0, 0));
    r.keys("<C-i>");
    assert_eq!(r.cursor_line_col(), (2, 0));
}

#[test]
fn view_and_pending_display() {
    let mut r = Run::new("a", 0);
    r.keys("zz");
    assert!(r
        .effects
        .contains(&Effect::View(super::engine::ViewAction::AlignCenter)));
    r.keys("\"a2");
    assert_eq!(r.engine.pending_display(), "\"a2");
    r.keys("<esc>g");
    assert_eq!(r.engine.pending_display(), "g");
}

#[test]
fn external_text_sync_is_undoable() {
    let mut r = Run::new("abc", 0);
    r.engine.sync_text("abXc");
    r.mirror = Text::new("abXc");
    assert_eq!(r.text(), "abXc");
    r.keys("u");
    assert_eq!(r.text(), "abc");
}

#[test]
fn empty_document_is_safe() {
    let r = run("", 0, "wbexdcfoo<esc>uU%yp>J<C-c>gg");
    assert_eq!(r.text(), "\t# foofoo");
    let r = run("", 0, "lhjk/x<ret>nNmi(o<esc>");
    assert_eq!(r.text(), "\n");
}

// ── Keymaps ──────────────────────────────────────────────────────────────

fn with_keymap(text: &str, bind: &[(super::engine::Mode, &str, &[&str])]) -> Run {
    use super::keymap::{parse_path, Command, KeyNode, KeyTrie, Keymaps};
    let mut maps = Keymaps::default();
    for (mode, path, commands) in bind {
        let mut node = KeyNode::default();
        let commands = commands
            .iter()
            .map(|c| Command::parse(c).unwrap())
            .collect();
        node.bind(&parse_path(path).unwrap(), KeyTrie::Leaf(commands));
        maps.for_mode_mut(*mode).merge(node);
    }
    let mut r = Run::new(text, 0);
    r.engine.set_keymaps(maps);
    r
}

#[test]
fn insert_mode_sequence_escapes_and_flushes() {
    let jk: &[&str] = &["normal_mode"];
    let mut r = with_keymap("x", &[(Mode::Insert, "j k", jk)]);
    r.keys("iajkd");
    assert_eq!(r.engine.mode(), Mode::Normal);
    assert_eq!(r.text(), "a");
    // A `j` that turns out not to start `j k` is typed after all.
    let mut r = with_keymap("x", &[(Mode::Insert, "j k", jk)]);
    r.keys("ijab<esc>");
    assert_eq!(r.text(), "jabx");
}

#[test]
fn remaps_to_typable_commands_and_sequences() {
    let save: &[&str] = &[":w"];
    let r = with_keymap("a", &[(Mode::Normal, "C-s", save)])
        .keys("<C-s>")
        .effects
        .clone();
    assert!(r.contains(&Effect::Command {
        name: "w".into(),
        args: vec![]
    }));
    let dup: &[&str] = &["extend_line_below", "yank", "paste_after"];
    let mut r = with_keymap("a\nb\n", &[(Mode::Normal, "g q", dup)]);
    r.keys("gq");
    assert_eq!(r.text(), "a\na\nb\n");
    // The rest of `g` survives the merge.
    r.keys("ge");
    assert_eq!(r.cursor_line_col().0, 3);
}

#[test]
fn sticky_view_mode_stays_open_until_esc() {
    let mut r = Run::new("a", 0);
    r.keys("Zjj");
    let scrolls = r
        .effects
        .iter()
        .filter(|e| matches!(e, Effect::View(super::engine::ViewAction::ScrollLines(1))))
        .count();
    assert_eq!(scrolls, 2);
    assert_eq!(r.engine.pending_display(), "Z");
    r.keys("<esc>");
    assert_eq!(r.engine.pending_display(), "");
}

#[test]
fn unbound_keys_are_reported_only_at_the_top_level() {
    let mut r = Run::new("a", 0);
    r.keys("<C-F5>");
    assert!(r.engine.last_key_unhandled());
    r.keys("g<C-F5>");
    assert!(!r.engine.last_key_unhandled());
    assert_eq!(r.engine.pending_display(), "");
}

#[test]
fn with_host_typing_unbound_insert_keys_are_left_to_the_host() {
    let mut r = Run::new("x", 0);
    r.engine.set_host_types(true);
    r.keys("i");
    r.engine.process_key(super::key::KeyEvent::char('a'));
    assert!(r.engine.last_key_unhandled(), "the host types `a`");
    assert_eq!(r.text(), "x");
    r.engine.process_key(super::key::KeyEvent::esc());
    assert!(!r.engine.last_key_unhandled());
    assert_eq!(r.engine.mode(), Mode::Normal);
}

#[test]
fn with_host_typing_a_completed_sequence_takes_back_what_the_host_typed() {
    let jk: &[&str] = &["normal_mode"];
    let mut r = with_keymap("x", &[(Mode::Insert, "j k", jk)]);
    r.engine.set_host_types(true);
    r.keys("i");
    // The host types `j`...
    r.engine.process_key(super::key::KeyEvent::char('j'));
    assert!(r.engine.last_key_unhandled());
    r.engine.sync_text("jx");
    r.mirror = Text::new("jx");
    // ...and `k` completes `j k`: the engine deletes the `j`.
    r.keys("k");
    assert_eq!(r.text(), "x");
    assert_eq!(r.engine.mode(), Mode::Normal);
}

#[test]
fn with_host_typing_an_abandoned_sequence_leaves_the_next_key_to_the_host() {
    let jk: &[&str] = &["normal_mode"];
    let mut r = with_keymap("x", &[(Mode::Insert, "j k", jk)]);
    r.engine.set_host_types(true);
    r.keys("i");
    r.engine.process_key(super::key::KeyEvent::char('j'));
    r.engine.sync_text("jx");
    r.mirror = Text::new("jx");
    let effects = r.engine.process_key(super::key::parse_keys("<ret>")[0]);
    assert!(effects.is_empty(), "nothing typed twice: {effects:?}");
    assert!(r.engine.last_key_unhandled(), "the host gets Enter");
    assert_eq!(r.engine.mode(), Mode::Insert);
}

//! Mirror the Helix engine into an editor through [`TextEditorPort`], and
//! read the editor's carets back. No Godot types, so it runs under test
//! against `MockTextEdit`.

use crate::bridge::port::TextEditorPort;
use crate::helix::{ChangeSet, Mode, Range, Selection, Text};
use crate::types::CharLineCol;

/// One caret as the editor reports it: `(line, col)` and its selection origin.
pub(crate) type CaretReading = ((i32, i32), Option<(i32, i32)>);

fn line_col(text: &Text, pos: usize) -> CharLineCol {
    let (line, col) = text.line_col(pos.min(text.len()));
    CharLineCol::new(to_i32(line), to_i32(col))
}

fn to_i32(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn pos_at(text: &Text, line: i32, col: i32) -> usize {
    text.pos_at(
        usize::try_from(line).unwrap_or(0),
        usize::try_from(col).unwrap_or(0),
    )
}

/// Apply `cs` to the editor. `mirror` holds the editor's text before the
/// change, so its offsets resolve to lines and columns; it is updated too.
pub(crate) fn apply_changes(port: &mut dyn TextEditorPort, mirror: &mut Text, cs: &ChangeSet) {
    // Back to front, so the positions of earlier changes stay valid.
    for change in cs.changes().iter().rev() {
        let from = line_col(mirror, change.from);
        if change.to > change.from {
            let to = line_col(mirror, change.to);
            port.remove_text(from.line, from.col, to.line, to.col);
        }
        if !change.insert.is_empty() {
            port.insert_text(&change.insert, from.line, from.col);
        }
    }
    cs.apply(mirror);
}

/// Show `selection` as the editor's carets: the primary range on caret 0,
/// the rest after it. A one-char block cursor is a bare caret, since the
/// plugin draws the block; anything wider is an editor selection. In Insert
/// mode every caret sits at its range's head with no selection, so typing
/// inserts rather than replacing.
pub(crate) fn push_selection(
    port: &mut dyn TextEditorPort,
    text: &Text,
    selection: &Selection,
    mode: Mode,
) {
    port.begin_multicaret_edit();
    port.deselect();
    port.remove_secondary_carets();
    let primary = selection.primary_index();
    let order = std::iter::once(selection.primary()).chain(
        selection
            .ranges()
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != primary)
            .map(|(_, r)| *r),
    );
    for (n, range) in order.enumerate() {
        let (caret_pos, select) = caret_for(range, mode);
        let caret = line_col(text, caret_pos);
        let index = if n == 0 {
            port.set_caret_line_for(caret.line, 0);
            port.set_caret_column_for(caret.col, 0);
            0
        } else {
            let index = port.add_caret(caret.line, caret.col);
            if index < 0 {
                continue;
            }
            index
        };
        if select {
            port.select_for_caret(
                line_col(text, range.anchor),
                line_col(text, range.head),
                index,
            );
        }
    }
    port.end_multicaret_edit();
}

/// Where the editor caret for `range` goes, and whether it shows a selection.
fn caret_for(range: Range, mode: Mode) -> (usize, bool) {
    match mode {
        Mode::Insert => (range.head, false),
        _ if range.len() <= 1 => (range.cursor(), false),
        _ => (range.head, true),
    }
}

/// The editor's carets, primary first.
pub(crate) fn read_carets(port: &dyn TextEditorPort) -> Vec<CaretReading> {
    (0..port.get_caret_count().max(1))
        .map(|i| {
            let head = (port.get_caret_line_for(i), port.get_caret_column_for(i));
            let origin = port.selection_origin_for(i).map(|o| (o.line, o.col));
            (head, origin)
        })
        .collect()
}

/// The selection the editor's carets describe, for when the user moved them
/// (a click, a drag, Godot's own search). A bare caret is a one-char block
/// cursor outside Insert mode and an insertion point inside it.
pub(crate) fn selection_from_carets(text: &Text, carets: &[CaretReading], mode: Mode) -> Selection {
    let ranges: Vec<Range> = carets
        .iter()
        .map(|&((line, col), origin)| {
            let head = pos_at(text, line, col);
            match origin {
                Some((o_line, o_col)) => Range::new(pos_at(text, o_line, o_col), head),
                None if mode == Mode::Insert => Range::new(head, head),
                None => Range::point(text, head),
            }
        })
        .collect();
    Selection::new(ranges, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helix::{parse_keys, Change, Engine};
    use crate::testing::mock_text_edit::MockTextEdit;

    fn press(engine: &mut Engine, port: &mut MockTextEdit, mirror: &mut Text, keys: &str) {
        for key in parse_keys(keys) {
            for effect in engine.process_key(key) {
                if let crate::helix::Effect::Edit(cs) = effect {
                    apply_changes(port, mirror, &cs);
                }
            }
        }
        push_selection(port, engine.text(), engine.selection(), engine.mode());
    }

    #[test]
    fn multi_line_changes_reach_the_editor() {
        let mut port = MockTextEdit::new("one\ntwo\nthree");
        let mut mirror = Text::new("one\ntwo\nthree");
        let cs = ChangeSet::new(vec![
            Change::new(0, 3, "1"),
            Change::new(4, 8, ""),
            Change::new(13, 13, "\nfour"),
        ]);
        apply_changes(&mut port, &mut mirror, &cs);
        assert_eq!(port.get_text(), "1\nthree\nfour");
        assert_eq!(mirror.to_string(), port.get_text());
    }

    #[test]
    fn engine_edits_and_selections_mirror_into_the_editor() {
        let src = "foo bar\nbaz qux\n";
        let mut engine = Engine::new(src);
        let mut port = MockTextEdit::new(src);
        let mut mirror = Text::new(src);

        press(&mut engine, &mut port, &mut mirror, "w");
        assert_eq!(port.carets_with_selection(), vec![(0, 4, Some((0, 0)))]);

        press(&mut engine, &mut port, &mut mirror, "d");
        assert_eq!(port.get_text(), "bar\nbaz qux\n");
        // A one-char block cursor is a bare caret on its char.
        assert_eq!(port.carets_with_selection(), vec![(0, 0, None)]);

        press(&mut engine, &mut port, &mut mirror, "xC");
        assert_eq!(engine.selection().len(), 2);
        assert_eq!(port.get_caret_count(), 2);

        press(&mut engine, &mut port, &mut mirror, ",u");
        assert_eq!(port.get_text(), src);
        assert_eq!(mirror.to_string(), src);
    }

    #[test]
    fn insert_mode_shows_bare_carets_at_heads() {
        let src = "foo bar";
        let mut engine = Engine::new(src);
        let mut port = MockTextEdit::new(src);
        let mut mirror = Text::new(src);
        press(&mut engine, &mut port, &mut mirror, "wi");
        assert_eq!(port.carets_with_selection(), vec![(0, 0, None)]);
        press(&mut engine, &mut port, &mut mirror, "<esc>wa");
        assert_eq!(port.carets_with_selection(), vec![(0, 4, None)]);
    }

    #[test]
    fn carets_read_back_into_a_selection() {
        let text = Text::new("hello\nworld");
        let carets = vec![((0, 4), Some((0, 1))), ((1, 2), None)];
        let sel = selection_from_carets(&text, &carets, Mode::Normal);
        assert_eq!(sel.ranges(), &[Range::new(1, 4), Range::new(8, 9)]);
        let sel = selection_from_carets(&text, &carets, Mode::Insert);
        assert_eq!(sel.ranges()[1], Range::new(8, 8));
        // A backward drag keeps its direction.
        let sel = selection_from_carets(&text, &[((0, 1), Some((0, 4)))], Mode::Normal);
        assert_eq!(sel.primary(), Range::new(4, 1));
    }

    #[test]
    fn reading_what_was_pushed_round_trips() {
        let src = "foo bar baz";
        let mut engine = Engine::new(src);
        let mut port = MockTextEdit::new(src);
        let mut mirror = Text::new(src);
        press(&mut engine, &mut port, &mut mirror, "%sba<ret>");
        let carets = read_carets(&port);
        let back = selection_from_carets(engine.text(), &carets, engine.mode());
        assert_eq!(back.ranges(), engine.selection().ranges());
    }
}

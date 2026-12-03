//! What Godot tells us about the language in a `CodeEdit`: its comment
//! delimiters, which `C-c` (toggle_comments) uses.

/// What the editor exposes about its language.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Signals {
    /// `CodeEdit.get_comment_delimiters()`: line delimiters are one token
    /// (`#`), block delimiters a space-separated pair (`/* */`).
    pub(crate) comment_delimiters: Vec<String>,
}

/// The line-comment token for `delimiters`: the shortest single-token
/// delimiter. GDScript registers both `#` and `##` (doc comments), and the
/// regular prefix is the shorter one. Block pairs (`/* */`) contain a space
/// and are skipped.
pub(crate) fn line_comment_delimiter(delimiters: &[String]) -> Option<&str> {
    delimiters
        .iter()
        .map(|d| d.trim())
        .filter(|d| !d.is_empty() && !d.contains(' '))
        .min_by_key(|d| d.len())
}

/// Collect the [`Signals`] for `editor`.
pub(crate) fn read_signals(editor: &godot::obj::Gd<godot::classes::CodeEdit>) -> Signals {
    let delimiters = editor.get_comment_delimiters();
    Signals {
        comment_delimiters: (0..delimiters.len())
            .filter_map(|i| delimiters.get(i))
            .map(|d| d.to_string())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_delimiter_is_the_shortest_single_token() {
        let d = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(line_comment_delimiter(&d(&["##", "#"])), Some("#"));
        assert_eq!(line_comment_delimiter(&d(&["/* */", "//"])), Some("//"));
        assert_eq!(line_comment_delimiter(&d(&["/* */"])), None);
        assert_eq!(line_comment_delimiter(&d(&[])), None);
    }
}

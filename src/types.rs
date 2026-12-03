//! Small shared types: coordinates, the mode as the UI sees it, and the
//! snapshot the controller hands the UI after every key.

/// Boolean-replacement for the Vim `!` modifier.
///
/// `handle_quit(id, editor, ForceOverride::Force)` is self-documenting
/// where `handle_quit(id, editor, true)` leaves the reader guessing
/// which of several booleans "true" refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ForceOverride {
    Normal,
    Force,
}

impl ForceOverride {
    #[must_use]
    pub(crate) const fn is_force(self) -> bool {
        matches!(self, Self::Force)
    }
}

impl From<bool> for ForceOverride {
    fn from(force: bool) -> Self {
        if force {
            Self::Force
        } else {
            Self::Normal
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// CharLineCol / GraphemeLineCol -- the two column-counting conventions
// ─────────────────────────────────────────────────────────────────────────────

/// Godot-facing `(line, col)` where columns count Unicode codepoints.
///
/// This is the unit CodeEdit's API speaks. Distinct from [`GraphemeLineCol`]
/// to prevent silently mixing the two column conventions -- a `CharLineCol`
/// cannot be passed where a `GraphemeLineCol` is expected without an explicit
/// conversion through the codec layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CharLineCol {
    pub(crate) line: i32,
    pub(crate) col: i32,
}

impl CharLineCol {
    #[must_use]
    pub(crate) const fn new(line: i32, col: i32) -> Self {
        Self { line, col }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// PixelPos
// ─────────────────────────────────────────────────────────────────────────────

/// Tri-state status bar message that makes the illegal state unrepresentable.
///
/// Previously `(Option<String>, bool)` where `(None, true)` was expressible
/// but meaningless. This enum collapses the flag into the variant, and drives
/// display color (red for `Error`, default for `Info`) from the type itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum StatusMessage {
    #[default]
    None,
    /// e.g. "3 lines yanked" -- rendered in default color.
    Info(String),
    /// e.g. "Pattern not found" -- rendered in red.
    Error(String),
}

impl StatusMessage {
    #[must_use]
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Self::None => Option::None,
            Self::Info(msg) | Self::Error(msg) => Some(msg.as_str()),
        }
    }

    #[must_use]
    pub(crate) const fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }

    #[must_use]
    #[allow(dead_code)] // Reserved for status bar rendering
    pub(crate) const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Mode and cursor style
// ─────────────────────────────────────────────────────────────────────────────

/// The editing mode, as the UI and key routing see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Mode {
    Normal,
    Select,
    Insert,
    /// A `:`, search or other prompt is open.
    Prompt,
}

impl Mode {
    /// Helix's status-line name.
    #[must_use]
    pub(crate) const fn short_name(self) -> &'static str {
        match self {
            Self::Normal | Self::Prompt => "NOR",
            Self::Select => "SEL",
            Self::Insert => "INS",
        }
    }

    /// Modes where keys are text, so panel shortcuts must not take them.
    #[must_use]
    pub(crate) const fn is_text_entry(self) -> bool {
        matches!(self, Self::Insert | Self::Prompt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CursorShape {
    Block,
    VerticalBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CursorStyle {
    pub(crate) shape: CursorShape,
    pub(crate) blink: bool,
}

impl CursorStyle {
    #[must_use]
    pub(crate) const fn for_mode(mode: Mode) -> Self {
        match mode {
            Mode::Normal | Mode::Select => Self {
                shape: CursorShape::Block,
                blink: false,
            },
            Mode::Insert | Mode::Prompt => Self {
                shape: CursorShape::VerticalBar,
                blink: true,
            },
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// UiSnapshot -- data contract between controller and UI
// ─────────────────────────────────────────────────────────────────────────────

/// An open prompt, for the status bar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CommandLineState {
    /// `:`, `search:`, `select:` and the like.
    pub(crate) label: String,
    pub(crate) input: String,
    /// Char offset within `input` (not byte offset).
    pub(crate) cursor: usize,
}

/// Engine state for the UI, built once per keystroke by the controller.
#[derive(Debug)]
pub(crate) struct UiSnapshot {
    pub(crate) mode: Mode,
    pub(crate) cursor_style: CursorStyle,
    pub(crate) message: StatusMessage,
    /// `Some` while a prompt is open.
    pub(crate) cmdline: Option<CommandLineState>,
    /// Register a macro is being recorded into.
    pub(crate) recording_register: Option<char>,
    /// Where the block cursor goes when Godot's caret is elsewhere: the
    /// caret sits at a forward selection's exclusive end, the block on the
    /// char before it.
    pub(crate) visual_head: Option<CharLineCol>,
    /// Keys of an unfinished command, such as `g` or `space w`.
    pub(crate) pending_keys: String,
    /// Number of selections.
    pub(crate) cursor_count: usize,
}

//! Prompt-level context placement, independent of selection state and Dialoguer themes.
use console::Style;
use std::borrow::Cow;

pub(crate) mod text;

/// Where contextual information appears relative to the question and choices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContextPosition {
    /// Do not display this contextual block.
    Hidden,
    /// Include context on the question's heading, before the theme's suffix.
    #[default]
    Inline,
    /// Display context above the question.
    Above,
    /// Display context below the heading, before vertical options.
    /// Confirm's question and buttons form one block, so context follows that block.
    Below,
    /// Display context after choices and validation. Keyboard hints follow other footer context.
    Footer,
}

/// Overflow policy for question headings and contextual rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum HeadingOverflow {
    /// Wrap when visible help or inline context is present; otherwise retain the widget's legacy policy.
    #[default]
    Auto,
    /// Wrap at word boundaries, splitting oversized words only between graphemes.
    /// A grapheme wider than an empty row is omitted rather than split.
    Wrap,
    /// Truncate standalone headings and context rows to the terminal width.
    /// Confirm's combined question/buttons block still wraps to retain its controls.
    Truncate,
}

/// Focused presentation settings shared by Select, MultiSelect and Confirm.
///
/// Question and answer styling still belongs to Dialoguer's `Theme`. Help defaults
/// to a dim inline annotation with ` - `; keyboard hints default to the footer.
/// Proactive constraint hints are opt-in. Validation errors remain visible below
/// choices. Completed summaries always omit all contextual information.
///
/// ```no_run
/// use choisir::{ContextPosition, PromptLayout, Select};
/// let value = Select::new().with_prompt("Package").with_help("Choose a package")
///     .layout(PromptLayout { help_position: ContextPosition::Footer,
///         keybindings_position: ContextPosition::Hidden, ..Default::default() })
///     .item(1, "console").interact()?;
/// # Ok::<(), choisir::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct PromptLayout {
    /// Placement of `.with_help(...)` text (default: Inline).
    pub help_position: ContextPosition,
    /// Help and proactive constraint-hint styling (default: dim terminal foreground).
    pub help_style: Style,
    /// Separator between the question and inline context (default: ` - `).
    /// Control characters and escape sequences are sanitized before display.
    pub help_separator: Cow<'static, str>,
    /// Placement of keyboard hints (default: Footer); Hidden suppresses them.
    pub keybindings_position: ContextPosition,
    /// Placement of proactive selection-limit guidance (default: Hidden).
    /// Does not suppress red validation errors when the selected count is invalid.
    pub constraint_hints_position: ContextPosition,
    /// Overflow policy (default: Auto). Tiny frames prioritize interaction over context.
    pub heading_overflow: HeadingOverflow,
}

impl Default for PromptLayout {
    fn default() -> Self {
        Self {
            help_position: ContextPosition::Inline,
            help_style: Style::new().for_stderr().dim(),
            help_separator: Cow::Borrowed(" - "),
            keybindings_position: ContextPosition::Footer,
            constraint_hints_position: ContextPosition::Hidden,
            heading_overflow: HeadingOverflow::Auto,
        }
    }
}

impl PromptLayout {
    /// Above-question help and legacy truncating selection headings.
    /// Confirm retains its wrapped question/buttons presentation.
    pub fn legacy() -> Self {
        Self {
            help_position: ContextPosition::Above,
            heading_overflow: HeadingOverflow::Truncate,
            ..Self::default()
        }
    }
}

// No option/state dependency: a future text-input widget can reuse the same metadata.
#[derive(Clone, Debug, Default)]
pub(crate) struct PromptMetadata {
    pub question: String,
    pub help: Option<String>,
}

impl PromptMetadata {
    pub fn help_text(&self) -> Option<String> {
        self.help
            .as_ref()
            .map(|text| clean(text).trim().to_owned())
            .filter(|text| !text.is_empty())
    }
}

// Caller content must not inject cursor control or unaccounted physical rows.
pub(crate) fn clean(text: &str) -> String {
    console::strip_ansi_codes(text)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

// Explicit full-reset boundaries isolate context from an outer Theme's question
// attributes. Unlike nested match-span resets, these must not restore the question style.
pub(crate) fn isolated(text: &str) -> String {
    format!("\x1b[m{}\x1b[m", text.replace("\x1b[0m", "\x1b[m"))
}

pub(crate) fn plain_boundaries(text: String) -> String {
    // NO_COLOR output should stay plain when only our inert isolation boundaries remain.
    if console::AnsiCodeIterator::new(&text).any(|(part, ansi)| ansi && part != "\x1b[m") {
        text
    } else {
        text.replace("\x1b[m", "")
    }
}

#[cfg(test)]
mod tests;

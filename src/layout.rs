//! Prompt context and option description layout, independent of selection state and Dialoguer themes.
use console::Style;
use std::borrow::Cow;

pub(crate) mod blocks;
pub(crate) mod description;
pub(crate) mod text;

// Caller controls are sanitized before this boundary is introduced; it never reaches terminal output.
pub(crate) const CONFIRM_BOUNDARY: char = '\u{1e}';

/// Placement of Confirm's buttons, independent of contextual-help placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfirmPosition {
    /// Prefer the question line; MinimalTheme moves the complete pair together on overflow.
    #[default]
    Inline,
    /// Always place controls below the question and any Below-positioned context.
    Below,
}

/// Placement of Input's editable line, independent of contextual-help placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputPosition {
    /// Inline without visible help/guidance; below when help or configured constraint guidance is visible.
    #[default]
    Auto,
    /// Prefer editing beside the question; fall back below if the prefix consumes the available width.
    Inline,
    /// Edit on a separate line after the heading.
    Below,
}

/// Presentation of a configured Input default; neither mode is an informational placeholder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DefaultDisplay {
    /// Dim preview at the editable origin, replaced on typing (default).
    #[default]
    Ghost,
    /// A theme-generated default hint, separate from editable text.
    Hint,
}

/// Placement of structured option descriptions, independent of horizontal choices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DescriptionPosition {
    /// Keep the description on its own indented, clipped row (default).
    #[default]
    Below,
    /// Append to a single-line themed label, truncating the description with `…`.
    /// Multiline item themes retain their output and use Below for that item.
    Inline,
}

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
    /// With inline Confirm controls, context follows the combined question/buttons block.
    /// With Below controls, context sits between the heading and buttons.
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

/// Focused presentation settings shared by Input, Select, MultiSelect and Confirm.
///
/// Question and answer styling still belongs to Dialoguer's `Theme`. Help defaults
/// to a dim inline annotation with ` - `; keyboard hints default to the footer.
/// Proactive constraint hints are opt-in. Validation errors remain visible below
/// choices. Completed summaries always omit all contextual information.
/// Structured option descriptions are dimmed Below by default. Inline descriptions
/// keep one physical row, prioritizing the label and ellipsizing explanatory text.
/// Input defaults to ghost previews and Auto editor placement; built-in constraints share
/// the guidance settings, and String Input can opt into a separate grapheme counter.
/// Option descriptions and selection-limit rules do not apply to Input.
/// Confirm defaults to Inline controls; Below controls follow the heading and Below context.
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
    /// Placement of proactive selection-limit or built-in Input-constraint guidance (default: Hidden).
    /// Does not suppress validation errors; Input checks constraints on Enter.
    pub constraint_hints_position: ContextPosition,
    /// Heading/context overflow policy (default: Auto). Does not wrap inline descriptions.
    /// Tiny frames prioritize interaction over context.
    pub heading_overflow: HeadingOverflow,
    /// Option description placement for Select/MultiSelect (default: Below).
    /// Input and Confirm ignore option-description settings.
    pub description_position: DescriptionPosition,
    /// Option description and inline separator style (default: dim terminal foreground).
    pub description_style: Style,
    /// Separator before an inline option description (default: ` - `).
    /// Sanitized before display; omitted when the description is empty or cannot fit.
    pub description_separator: Cow<'static, str>,
    /// Editable-line placement for Input only (default: Auto).
    pub input_position: InputPosition,
    /// Input default presentation (default: Ghost).
    pub input_default_display: DefaultDisplay,
    /// Input ghost-preview style (default: dim terminal foreground).
    pub input_ghost_style: Style,
    /// Confirmation-button placement (default: Inline). Other widgets ignore this setting.
    pub confirm_position: ConfirmPosition,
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
            description_position: DescriptionPosition::Below,
            description_style: Style::new().for_stderr().dim(),
            description_separator: Cow::Borrowed(" - "),
            input_position: InputPosition::Auto,
            input_default_display: DefaultDisplay::Ghost,
            input_ghost_style: Style::new().for_stderr().dim(),
            confirm_position: ConfirmPosition::Inline,
        }
    }
}

impl PromptLayout {
    /// Above-question help, truncating selection headings and plain Below descriptions.
    /// Input prefers inline editing with theme-owned default hints.
    /// Confirm retains Inline controls and its wrapped question/buttons presentation.
    pub fn legacy() -> Self {
        Self {
            help_position: ContextPosition::Above,
            heading_overflow: HeadingOverflow::Truncate,
            description_position: DescriptionPosition::Below,
            description_style: Style::new().for_stderr(),
            input_position: InputPosition::Inline,
            input_default_display: DefaultDisplay::Hint,
            ..Self::default()
        }
    }
}

// No option/state dependency: text input and selections share context without sharing editor state.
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

// Explicit full-reset boundaries isolate auxiliary text from a Theme's question/label
// attributes. Unlike nested match-span resets, these must not restore the outer style.
pub(crate) fn isolated(text: &str) -> String {
    format!("\x1b[m{}\x1b[m", text.replace("\x1b[0m", "\x1b[m"))
}

pub(crate) fn styled_text(style: &Style, text: &str) -> String {
    let empty = style.apply_to("").to_string();
    let Some(prefix) = empty.strip_suffix("\x1b[0m") else {
        return text.into();
    };
    // Restore the base after match resets, without crossing explicitly isolated context boundaries.
    let text = text.replace("\x1b[0m", &format!("\x1b[0m{prefix}"));
    style.apply_to(text).to_string()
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

#[cfg(test)]
mod description_tests;

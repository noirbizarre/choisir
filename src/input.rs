use crate::{
    CounterPosition, Error, PromptLayout, Result,
    backend::{Backend, Event as BackendEvent, PromptKind, PromptScope},
    keyboard::{self, InputAction},
    layout::{PromptMetadata, clean},
    lifecycle::{self, LifecycleRef, PromptSession},
    theme::{DEFAULT_THEME, DisplayRole, display::DisplayText},
};
#[cfg(test)]
use console::Key;
use console::Term;
use dialoguer::{InputValidator, theme::Theme};
use std::str::FromStr;

mod constraints;
mod editor;
mod session;
mod view;
use constraints::Constraints;
use editor::Editor;

type Validator<'a, T> = Box<dyn FnMut(&T) -> std::result::Result<(), String> + 'a>;

/// A typed, single-line text input with replace-on-type ghost defaults.
///
/// The default is separate from the editable buffer. Enter on an empty buffer
/// accepts and validates it; typing replaces its preview and deleting back to
/// empty restores it. Arrow keys never materialize a ghost for editing.
/// Use [`Self::with_initial_text`] for actual editable prefill.
///
/// ```no_run
/// let owner: String = choisir::Input::new().with_prompt("GitHub owner")
///     .default("noirbizarre".to_owned()).interact()?;
/// # Ok::<(), choisir::Error>(())
/// ```
///
/// Interaction requires FromStr, not Clone or Display. Only configuring a typed
/// default or value bound requires ToString; parsed answers are reported using submitted text.
/// String inputs support grapheme-length limits and optional counters; whole-string
/// pattern constraints require feature `regex`. Inclusive value bounds work on ordered types.
/// Built-ins run on Enter in length/pattern/value order before custom validators.
/// Escape/Ctrl+C cancel; optional methods return None. Up/Down and Tab are ignored.
pub struct Input<'a, T = String> {
    prompt: PromptMetadata,
    layout: PromptLayout,
    theme: &'a dyn Theme,
    default: Option<T>,
    default_text: Option<String>,
    initial: String,
    allow_empty: bool,
    show_default: bool,
    report: bool,
    validators: Vec<Validator<'a, T>>,
    constraints: Constraints<T>,
    display_text: DisplayText<'a>,
    lifecycle: LifecycleRef<'a>,
}

impl<T> Default for Input<'_, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, T> Input<'a, T> {
    /// Construct an input with MinimalTheme, ghost defaults and empty input prohibited.
    pub fn new() -> Self {
        Self::with_theme(&DEFAULT_THEME)
    }
    /// Construct an input with an existing Dialoguer theme.
    pub fn with_theme(theme: &'a dyn Theme) -> Self {
        Self {
            prompt: PromptMetadata::default(),
            layout: PromptLayout::default(),
            theme,
            default: None,
            default_text: None,
            initial: String::new(),
            allow_empty: false,
            show_default: true,
            report: true,
            validators: Vec::new(),
            constraints: Constraints::default(),
            display_text: None,
            lifecycle: None,
        }
    }
    /// Set the question. Caller-supplied control characters are sanitized.
    pub fn with_prompt(mut self, question: impl Into<String>) -> Self {
        self.prompt.question = question.into();
        self
    }
    /// Add separately styled help; Auto placement moves editing below a visible help-aware heading.
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.prompt.help = Some(help.into());
        self
    }
    /// Configure shared context plus Input position, ghost style and default display.
    pub fn layout(mut self, layout: PromptLayout) -> Self {
        self.layout = layout;
        self
    }
    /// Transform sanitized question/default-preview/accepted-answer display copies, never draft or typed values.
    /// The callback must be predictable across redraws. Help, counters and structural newlines are not passed in.
    pub fn display_text(mut self, transform: &'a dyn Fn(DisplayRole, &str) -> String) -> Self {
        self.display_text = Some(transform);
        self
    }
    /// Acquire an application guard after configuration/attendance checks, holding it through cleanup/reporting.
    /// Validation retries do not reacquire it; this also applies to scripted sessions.
    pub fn prompt_session(mut self, session: &'a PromptSession<'_>) -> Self {
        self.lifecycle = Some(session);
        self
    }
    /// Configure the value accepted on empty Enter. The original typed value is validated and moved out.
    /// Its display text need not parse back to the same value. Ordinary whitespace is preserved.
    pub fn default(mut self, value: T) -> Self
    where
        T: ToString,
    {
        self.default_text = Some(clean(&value.to_string()));
        self.default = Some(value);
        self
    }
    /// Set editable prefill, with the cursor at its end. Escape/control sequences are sanitized
    /// into single-line content; ordinary spaces are preserved. Emptying it restores the ghost.
    pub fn with_initial_text(mut self, text: impl Into<String>) -> Self {
        self.initial = clean(&text.into());
        self
    }
    /// Permit an empty submission without a default (default: false). A configured default takes precedence.
    /// Parsing and validators still apply, so an empty number can still fail.
    pub fn allow_empty(mut self, allow: bool) -> Self {
        self.allow_empty = allow;
        self
    }
    /// Show the default preview/hint (default: true). Does not affect accepting the default.
    pub fn show_default(mut self, show: bool) -> Self {
        self.show_default = show;
        self
    }
    /// Report the accepted textual value after cleanup (default: true), omitting prompt help.
    pub fn report(mut self, report: bool) -> Self {
        self.report = report;
        self
    }
    /// Set an inclusive lower bound on parsed values and original defaults.
    /// Only this builder requires ordering/formatting; submitted values are never formatted.
    /// Replaces the previous minimum. String bounds compare lexicographically.
    pub fn min_value(mut self, minimum: T) -> Self
    where
        T: PartialOrd + ToString,
    {
        self.constraints.set_minimum(minimum);
        self
    }
    /// Set an inclusive upper bound, replacing the previous maximum.
    /// Incomparable bounds (such as NaN) and reversed bounds are configuration errors.
    pub fn max_value(mut self, maximum: T) -> Self
    where
        T: PartialOrd + ToString,
    {
        self.constraints.set_maximum(maximum);
        self
    }
    /// Append a mutable typed validator, run after parsing and also on original typed defaults.
    /// Validators run after built-in constraints, in registration order; the first rejection is displayed.
    pub fn validate_with<V>(mut self, mut validator: V) -> Self
    where
        T: 'a,
        V: InputValidator<T> + 'a,
        V::Err: ToString,
    {
        self.validators.push(Box::new(move |value| {
            validator.validate(value).map_err(|error| error.to_string())
        }));
        self
    }
}

impl Input<'_, String> {
    /// Require at least this many Unicode graphemes in the actual String value.
    /// Checked on Enter; does not block editing or change the empty-input policy.
    pub fn min_length(mut self, minimum: usize) -> Self {
        self.constraints.min_length = Some(minimum);
        self.constraints.text = Some(String::as_str);
        self
    }
    /// Permit at most this many Unicode graphemes, replacing the previous maximum.
    pub fn max_length(mut self, maximum: usize) -> Self {
        self.constraints.max_length = Some(maximum);
        self.constraints.text = Some(String::as_str);
        self
    }
    /// Show a live grapheme counter (default: None). Empty drafts count the original default if present.
    /// Uses count/max, count/min for minimum-only bounds, or count without bounds.
    /// Color reflects length bounds only, independently of parsing, patterns and custom validators.
    pub fn counter(mut self, position: CounterPosition) -> Self {
        self.constraints.counter = position;
        self.constraints.text = Some(String::as_str);
        self
    }
    /// Require a whole-string Rust regex match (requires the optional `regex` feature).
    /// Replaces the previous pattern; invalid syntax is a configuration error before terminal access.
    #[cfg(feature = "regex")]
    pub fn pattern(mut self, pattern: impl Into<String>) -> Self {
        self.constraints.set_pattern(pattern.into());
        self
    }
}

impl<T: FromStr> Input<'_, T>
where
    T::Err: ToString,
{
    /// Read typed input on stderr. Escape/Ctrl+C return Error::Cancelled.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, cancellation, terminal or theme errors. Invalid answers retry.
    pub fn interact(self) -> Result<T> {
        self.interact_on(&Term::buffered_stderr())
    }
    /// Read input on stderr, returning None on Escape/Ctrl+C.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, terminal or theme errors.
    pub fn interact_opt(self) -> Result<Option<T>> {
        self.interact_on_opt(&Term::buffered_stderr())
    }
    /// Read typed input using a chosen terminal.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, cancellation, terminal or theme errors.
    pub fn interact_on(self, term: &Term) -> Result<T> {
        self.interact_on_opt(term)?.ok_or(Error::Cancelled)
    }
    /// Read optional input using a chosen terminal.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, terminal or theme errors. Constraints precede attendance checks.
    pub fn interact_on_opt(self, term: &Term) -> Result<Option<T>> {
        self.interact_backend(term)
    }

    /// Run the actual typed Input with a finite script (requires feature `testing`).
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, I/O/theme, script-exhaustion or cancellation errors.
    #[cfg(feature = "testing")]
    pub fn interact_with_session(self, session: &mut crate::testing::ScriptSession) -> Result<T> {
        self.interact_backend(session)?.ok_or(Error::Cancelled)
    }

    /// Run a scripted Input, returning None on Escape/Ctrl+C.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, I/O/theme or script-exhaustion errors.
    #[cfg(feature = "testing")]
    pub fn interact_with_session_opt(
        self,
        session: &mut crate::testing::ScriptSession,
    ) -> Result<Option<T>> {
        self.interact_backend(session)
    }

    pub(crate) fn interact_backend(mut self, backend: &dyn Backend) -> Result<Option<T>> {
        let _prompt = PromptScope::new(backend, PromptKind::Input);
        let presentation = self.constraints.prepare(self.default.as_ref())?;
        lifecycle::with_guard(backend, self.lifecycle, || {
            let Self {
                prompt,
                layout,
                theme,
                default,
                default_text,
                initial,
                allow_empty,
                show_default,
                report,
                validators,
                constraints,
                display_text,
                lifecycle: _,
            } = self;
            let mut editor = Editor::new(initial);
            let mut submission = Submission {
                default,
                validators,
                allow_empty,
                constraints,
            };
            let view = view::View {
                display_text,
                prompt: &prompt,
                layout: &layout,
                theme,
                default_text: default_text.as_deref(),
                show_default,
                constraints: presentation,
            };
            let mut session = session::Session::new(|operation| backend.execute(operation));
            let accepted = drive_events(
                &mut editor,
                &mut submission,
                default_text.as_deref(),
                || backend.read_event(),
                |editor| {
                    let (rows, cols) = backend.size();
                    let frame = view.frame(editor, rows as usize, cols as usize)?;
                    session.draw(&frame)?;
                    backend.observe_frame(
                        (rows, cols),
                        &frame.rows,
                        Some((frame.cursor_row, frame.cursor_column)),
                    );
                    Ok(())
                },
            )?;
            if let Some(answer) = accepted {
                let summary = view.summary(&answer.text, report, usize::from(backend.size().1))?;
                session.finish(summary.as_deref())?;
                Ok(Some(answer.value))
            } else {
                session.finish(None)?;
                Ok(None)
            }
        })
    }
    /// Alias for interact; the same Unicode-aware editor is used.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, cancellation, terminal or theme errors.
    pub fn interact_text(self) -> Result<T> {
        self.interact()
    }
    /// Alias for interact_on; the same Unicode-aware editor is used.
    /// # Errors
    /// Returns configuration, lifecycle-acquisition, cancellation, terminal or theme errors.
    pub fn interact_text_on(self, term: &Term) -> Result<T> {
        self.interact_on(term)
    }
}

struct Submission<'a, T> {
    default: Option<T>,
    validators: Vec<Validator<'a, T>>,
    allow_empty: bool,
    constraints: Constraints<T>,
}
impl<T: FromStr> Submission<'_, T>
where
    T::Err: ToString,
{
    fn submit(&mut self, text: &str) -> std::result::Result<T, String> {
        if text.is_empty() {
            if let Some(value) = &self.default {
                self.constraints.validate(value)?;
                for validator in &mut self.validators {
                    validator(value)?;
                }
                return Ok(self.default.take().unwrap());
            }
            if !self.allow_empty {
                return Err("Enter a value".into());
            }
        }
        let value = text.parse::<T>().map_err(|error| error.to_string())?;
        self.constraints.validate(&value)?;
        for validator in &mut self.validators {
            validator(&value)?;
        }
        Ok(value)
    }
}

struct Answer<T> {
    value: T,
    text: String,
}
#[cfg(test)]
fn drive<T: FromStr>(
    editor: &mut Editor,
    submission: &mut Submission<'_, T>,
    default_text: Option<&str>,
    mut read: impl FnMut() -> Result<Key>,
    draw: impl FnMut(&mut Editor) -> Result<()>,
) -> Result<Option<Answer<T>>>
where
    T::Err: ToString,
{
    drive_events(
        editor,
        submission,
        default_text,
        || read().map(BackendEvent::Key),
        draw,
    )
}

fn drive_events<T: FromStr>(
    editor: &mut Editor,
    submission: &mut Submission<'_, T>,
    default_text: Option<&str>,
    mut read: impl FnMut() -> Result<BackendEvent>,
    mut draw: impl FnMut(&mut Editor) -> Result<()>,
) -> Result<Option<Answer<T>>>
where
    T::Err: ToString,
{
    loop {
        draw(editor)?;
        let BackendEvent::Key(key) = read()? else {
            continue;
        };
        match keyboard::decode_input(key) {
            InputAction::Cancel => return Ok(None),
            InputAction::Submit => match submission.submit(&editor.buffer) {
                Ok(value) => {
                    return Ok(Some(Answer {
                        value,
                        text: if editor.buffer.is_empty() {
                            default_text.unwrap_or("").into()
                        } else {
                            editor.buffer.clone()
                        },
                    }));
                }
                Err(error) => editor.feedback = Some(error),
            },
            action => editor.apply(action),
        }
    }
}

#[cfg(test)]
mod tests;

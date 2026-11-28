use crate::{
    Error, PromptLayout, Result,
    keyboard::{self, InputAction},
    layout::{PromptMetadata, clean},
    theme::DEFAULT_THEME,
};
use console::{Key, Term};
use dialoguer::{InputValidator, theme::Theme};
use std::str::FromStr;

mod editor;
mod session;
mod view;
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
/// default requires ToString; parsed answers are reported using submitted text.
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
    /// Append a mutable typed validator, run after parsing and also on original typed defaults.
    /// Validators run in registration order; the first rejection is displayed for correction.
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

impl<T: FromStr> Input<'_, T>
where
    T::Err: ToString,
{
    /// Read typed input on stderr. Escape/Ctrl+C return Error::Cancelled.
    /// # Errors
    /// Returns cancellation, terminal or theme errors. Parse/validation errors are retried in the prompt.
    pub fn interact(self) -> Result<T> {
        self.interact_on(&Term::buffered_stderr())
    }
    /// Read input on stderr, returning None on Escape/Ctrl+C.
    /// # Errors
    /// Returns terminal or theme errors.
    pub fn interact_opt(self) -> Result<Option<T>> {
        self.interact_on_opt(&Term::buffered_stderr())
    }
    /// Read typed input using a chosen terminal.
    /// # Errors
    /// Returns cancellation, terminal or theme errors.
    pub fn interact_on(self, term: &Term) -> Result<T> {
        self.interact_on_opt(term)?.ok_or(Error::Cancelled)
    }
    /// Read optional input using a chosen terminal.
    /// # Errors
    /// Returns terminal or theme errors; unattended terminals are rejected.
    pub fn interact_on_opt(self, term: &Term) -> Result<Option<T>> {
        if !term.is_term() {
            return Err(Error::NotTerminal);
        }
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
        } = self;
        let mut editor = Editor::new(initial);
        let mut submission = Submission {
            default,
            validators,
            allow_empty,
        };
        let view = view::View {
            prompt: &prompt,
            layout: &layout,
            theme,
            default_text: default_text.as_deref(),
            show_default,
        };
        let mut session = session::Session::new(|operation| session::terminal(term, operation));
        let accepted = drive(
            &mut editor,
            &mut submission,
            default_text.as_deref(),
            || Ok(term.read_key_raw()?),
            |editor| {
                let (rows, cols) = term.size();
                session.draw(&view.frame(editor, rows as usize, cols as usize)?)
            },
        )?;
        if let Some(answer) = accepted {
            let summary = view.summary(&answer.text, report, usize::from(term.size().1))?;
            session.finish(summary.as_deref())?;
            Ok(Some(answer.value))
        } else {
            session.finish(None)?;
            Ok(None)
        }
    }
    /// Alias for interact; the same Unicode-aware editor is used.
    /// # Errors
    /// Returns cancellation, terminal or theme errors.
    pub fn interact_text(self) -> Result<T> {
        self.interact()
    }
    /// Alias for interact_on; the same Unicode-aware editor is used.
    /// # Errors
    /// Returns cancellation, terminal or theme errors.
    pub fn interact_text_on(self, term: &Term) -> Result<T> {
        self.interact_on(term)
    }
}

struct Submission<'a, T> {
    default: Option<T>,
    validators: Vec<Validator<'a, T>>,
    allow_empty: bool,
}
impl<T: FromStr> Submission<'_, T>
where
    T::Err: ToString,
{
    fn submit(&mut self, text: &str) -> std::result::Result<T, String> {
        if text.is_empty() {
            if let Some(value) = &self.default {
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
fn drive<T: FromStr>(
    editor: &mut Editor,
    submission: &mut Submission<'_, T>,
    default_text: Option<&str>,
    mut read: impl FnMut() -> Result<Key>,
    mut draw: impl FnMut(&mut Editor) -> Result<()>,
) -> Result<Option<Answer<T>>>
where
    T::Err: ToString,
{
    loop {
        draw(editor)?;
        match keyboard::decode_input(read()?) {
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

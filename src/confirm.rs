use crate::{
    CounterPosition, Error, PromptLayout, Result, SearchMode,
    backend::{Backend, PromptKind, PromptScope},
    interaction,
    layout::PromptMetadata,
    lifecycle::{self, LifecycleRef, PromptSession},
    render::RenderContext,
    state::{Confirmation, Item, State},
    theme::{DEFAULT_THEME, DisplayRole, display::DisplayText},
};
use console::Term;
use dialoguer::theme::Theme;

/// A boolean confirmation with filled Yes/No buttons and arrow-key navigation.
///
/// Builders mirror Dialoguer 0.12's `Confirm`. Interaction returns choisir's
/// [`Result`], so changing the import is sufficient for most inferred-result callers.
/// Y/N confirms immediately unless [`Self::wait_for_newline`] is enabled;
/// Left/Right or Up/Down chooses a button and Enter confirms it.
///
/// ```no_run
/// use choisir::Confirm;
/// let confirmed: bool = Confirm::new().with_prompt("Are you sure?")
///     .default(false).interact()?;
/// # Ok::<(), choisir::Error>(())
/// ```
#[derive(Clone)]
pub struct Confirm<'a> {
    prompt: PromptMetadata,
    layout: PromptLayout,
    theme: &'a dyn Theme,
    default: Option<bool>,
    report: bool,
    show_default: bool,
    wait_for_newline: bool,
    display_text: DisplayText<'a>,
    lifecycle: LifecycleRef<'a>,
}

impl Default for Confirm<'static> {
    fn default() -> Self {
        Self::new()
    }
}

// Infer a local callback lifetime even when the default theme itself is static.
impl<'a> Confirm<'a> {
    /// Construct a confirmation with MinimalTheme and no implicit default answer.
    pub fn new() -> Self {
        Self::with_theme(&DEFAULT_THEME)
    }
}

impl<'a> Confirm<'a> {
    /// Construct a confirmation using Dialoguer's existing confirmation theme hooks.
    pub fn with_theme(theme: &'a dyn Theme) -> Self {
        Self {
            prompt: PromptMetadata::default(),
            layout: PromptLayout::default(),
            theme,
            default: None,
            report: true,
            show_default: true,
            wait_for_newline: false,
            display_text: None,
            lifecycle: None,
        }
    }
    /// Set the question displayed beside or above the buttons, according to PromptLayout.
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt.question = prompt.into();
        self
    }
    /// Add prompt-level help, dimmed inline by default and omitted from accepted summaries.
    /// With Below controls, Below-positioned help sits between the heading and buttons.
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.prompt.help = Some(help.into());
        self
    }
    /// Configure prompt context and keyboard hints without changing confirmation behavior.
    pub fn layout(mut self, layout: PromptLayout) -> Self {
        self.layout = layout;
        self
    }
    /// Transform sanitized question display text before context and structural boundaries are added.
    /// Confirm's boolean labels/answers remain theme-owned. The callback must be predictable across redraws.
    pub fn display_text(mut self, transform: &'a dyn Fn(DisplayRole, &str) -> String) -> Self {
        self.display_text = Some(transform);
        self
    }
    /// Acquire an application guard after attendance/preflight and hold it through cleanup/reporting.
    /// Cloning a Confirm borrows the same policy; each interaction acquires its own guard.
    pub fn prompt_session(mut self, session: &'a PromptSession<'_>) -> Self {
        self.lifecycle = Some(session);
        self
    }
    /// Set the answer accepted by Enter before navigating or pressing Y/N.
    /// Without a default, Enter waits until a choice has been made.
    pub fn default(mut self, value: bool) -> Self {
        self.default = Some(value);
        self
    }
    /// Display the accepted answer after interaction (default: true).
    pub fn report(mut self, report: bool) -> Self {
        self.report = report;
        self
    }
    /// Highlight the initial default button (default: true).
    /// Hiding the highlight does not disable accepting the default with Enter.
    pub fn show_default(mut self, show: bool) -> Self {
        self.show_default = show;
        self
    }
    /// Require Enter after Y/N (default: false). Arrow navigation always requires Enter.
    pub fn wait_for_newline(mut self, wait: bool) -> Self {
        self.wait_for_newline = wait;
        self
    }

    /// Return a boolean answer using stderr. Escape and Q are ignored.
    ///
    /// # Errors
    /// Returns lifecycle-acquisition/terminal/theme errors or [`Error::Cancelled`] on Ctrl+C.
    pub fn interact(self) -> Result<bool> {
        self.interact_on(&Term::buffered_stderr())
    }
    /// Return an answer or None on Escape, Q or Ctrl+C, using stderr.
    /// Cancellation is immediate, including with `wait_for_newline(true)`.
    ///
    /// # Errors
    /// Returns lifecycle-acquisition, terminal or theme errors.
    pub fn interact_opt(self) -> Result<Option<bool>> {
        self.interact_on_opt(&Term::buffered_stderr())
    }
    /// Return a boolean answer using a chosen terminal. Escape and Q are ignored.
    ///
    /// # Errors
    /// Returns lifecycle-acquisition/terminal/theme errors or [`Error::Cancelled`] on Ctrl+C.
    pub fn interact_on(self, term: &Term) -> Result<bool> {
        self.run(term, false)?.ok_or(Error::Cancelled)
    }
    /// Return an answer or None on Escape, Q or Ctrl+C using a chosen terminal.
    ///
    /// # Errors
    /// Returns lifecycle-acquisition, terminal or theme errors.
    pub fn interact_on_opt(self, term: &Term) -> Result<Option<bool>> {
        self.run(term, true)
    }

    /// Run the actual strict confirmation with a finite script (requires feature `testing`).
    /// Escape/Q remain ignored; Ctrl+C returns Error::Cancelled.
    /// # Errors
    /// Returns lifecycle-acquisition, I/O/theme, script-exhaustion or cancellation errors.
    #[cfg(feature = "testing")]
    pub fn interact_with_session(
        self,
        session: &mut crate::testing::ScriptSession,
    ) -> Result<bool> {
        self.run(session, false)?.ok_or(Error::Cancelled)
    }

    /// Run an optional scripted confirmation; Escape/Q/Ctrl+C return None.
    /// # Errors
    /// Returns lifecycle-acquisition, I/O/theme or script-exhaustion errors.
    #[cfg(feature = "testing")]
    pub fn interact_with_session_opt(
        self,
        session: &mut crate::testing::ScriptSession,
    ) -> Result<Option<bool>> {
        self.run(session, true)
    }

    fn state(&self, allow_cancel: bool, items: &[Item<bool>]) -> State {
        let mut state = State::new(items, SearchMode::Disabled, false, 0, 2, 0);
        state.active = self.default.map(|value| usize::from(!value));
        state.inline = true;
        state.shortcuts = vec![('y', 0), ('n', 1)];
        state.confirmation = Some(Confirmation {
            allow_cancel,
            wait_for_newline: self.wait_for_newline,
            show_default: self.show_default,
            interacted: false,
        });
        state
    }

    pub(crate) fn run(self, backend: &dyn Backend, allow_cancel: bool) -> Result<Option<bool>> {
        let _prompt = PromptScope::new(backend, PromptKind::Confirm);
        let items = choices();
        let mut state = self.state(allow_cancel, &items);
        let context = RenderContext {
            display_text: self.display_text,
            report: self.report,
            prompt: &self.prompt,
            layout: &self.layout,
            theme: self.theme,
            counter: CounterPosition::None,
        };
        lifecycle::with_guard(backend, self.lifecycle, || {
            if !interaction::run(backend, &items, &mut state, &context)? {
                return Ok(None);
            }
            Ok(state.active.map(|index| items[index].value))
        })
    }
}

fn choices() -> Vec<Item<bool>> {
    [(true, "Yes"), (false, "No")]
        .into_iter()
        .map(|(value, label)| Item {
            value,
            label: label.into(),
            description: None,
            selected: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{keyboard::Action, render};
    use console::Key;
    use std::{cell::Cell, fmt};

    fn scripted(confirm: Confirm<'_>, allow_cancel: bool, keys: Vec<Key>) -> Option<bool> {
        let items = choices();
        let mut state = confirm.state(allow_cancel, &items);
        let mut keys = keys.into_iter();
        let accepted = interaction::drive(
            &items,
            &mut state,
            || {
                Ok(keys
                    .next()
                    .expect("confirmation unexpectedly requested another key"))
            },
            |_| Ok(()),
        )
        .unwrap();
        accepted.then(|| items[state.active.unwrap()].value)
    }

    #[test]
    fn confirmations_return_booleans_for_defaults_arrows_and_case_insensitive_letters() {
        assert_eq!(
            scripted(Confirm::new().default(false), false, vec![Key::Enter]),
            Some(false)
        );
        assert_eq!(
            scripted(
                Confirm::new().default(false),
                false,
                vec![Key::ArrowLeft, Key::Enter]
            ),
            Some(true)
        );
        assert_eq!(
            scripted(
                Confirm::new().default(true),
                false,
                vec![Key::ArrowRight, Key::Enter]
            ),
            Some(false)
        );
        for (key, value) in [('y', true), ('Y', true), ('n', false), ('N', false)] {
            assert_eq!(
                scripted(Confirm::new(), false, vec![Key::Char(key)]),
                Some(value)
            );
        }
    }

    #[test]
    fn enter_without_a_default_waits_for_an_explicit_choice() {
        assert_eq!(
            scripted(
                Confirm::new(),
                false,
                vec![Key::Enter, Key::ArrowRight, Key::Enter]
            ),
            Some(true)
        );
        assert_eq!(
            scripted(
                Confirm::new(),
                false,
                vec![Key::Enter, Key::ArrowLeft, Key::Enter]
            ),
            Some(false)
        );
    }

    #[test]
    fn wait_for_newline_allows_changing_the_answer_before_enter() {
        assert_eq!(
            scripted(
                Confirm::new().wait_for_newline(true),
                false,
                vec![Key::Char('Y'), Key::Char('N'), Key::Enter]
            ),
            Some(false)
        );
    }

    #[test]
    fn only_optional_confirmations_allow_escape_and_q_but_control_c_always_cancels() {
        for key in [Key::Escape, Key::Char('q'), Key::Char('Q')] {
            assert_eq!(scripted(Confirm::new(), true, vec![key.clone()]), None);
            assert_eq!(
                scripted(Confirm::new(), false, vec![key, Key::Char('n')]),
                Some(false)
            );
        }
        assert_eq!(scripted(Confirm::new(), false, vec![Key::CtrlC]), None);
        assert_eq!(
            scripted(
                Confirm::new().wait_for_newline(true),
                true,
                vec![Key::Escape]
            ),
            None
        );
    }

    struct ObservedTheme {
        active: Cell<Option<bool>>,
        answered: Cell<Option<bool>>,
    }
    impl Theme for ObservedTheme {
        fn format_confirm_prompt(
            &self,
            f: &mut dyn fmt::Write,
            prompt: &str,
            default: Option<bool>,
        ) -> fmt::Result {
            self.active.set(default);
            write!(f, "{prompt} custom buttons")
        }
        fn format_confirm_prompt_selection(
            &self,
            f: &mut dyn fmt::Write,
            prompt: &str,
            answer: Option<bool>,
        ) -> fmt::Result {
            self.answered.set(answer);
            write!(f, "{prompt} custom answer")
        }
    }

    #[test]
    fn hidden_defaults_remain_acceptable_and_custom_confirm_hooks_receive_updated_focus() {
        assert_eq!(
            scripted(
                Confirm::new().default(false).show_default(false),
                false,
                vec![Key::Enter]
            ),
            Some(false)
        );
        let theme = ObservedTheme {
            active: Cell::new(Some(true)),
            answered: Cell::new(None),
        };
        let confirm = Confirm::with_theme(&theme)
            .default(false)
            .show_default(false)
            .report(false);
        let items = choices();
        let mut state = confirm.state(true, &items);
        let frame = render::frame(
            &items,
            &state,
            "Question",
            &theme,
            24,
            90,
            CounterPosition::None,
        )
        .unwrap();
        assert_eq!(frame[0], "Question custom buttons");
        assert_eq!(theme.active.get(), None);
        assert!(!confirm.report);
        state.apply(Action::Move(1), &items);
        render::frame(
            &items,
            &state,
            "Question",
            &theme,
            24,
            90,
            CounterPosition::None,
        )
        .unwrap();
        assert_eq!(theme.active.get(), Some(true));
        assert_eq!(
            render::summary(&items, &state, "Question", &theme).unwrap(),
            "Question custom answer"
        );
        assert_eq!(theme.answered.get(), Some(true));
    }

    #[test]
    fn the_complete_button_pair_stays_inline_at_exact_fit_and_moves_together_on_overflow() {
        use crate::{
            ConfirmPosition, ContextPosition, layout::PromptMetadata, theme::MinimalTheme,
        };
        for color in [false, true] {
            let mut theme = MinimalTheme::new();
            theme.confirm_selected_style = theme.confirm_selected_style.force_styling(color);
            theme.confirm_unselected_style = theme.confirm_unselected_style.force_styling(color);
            theme.confirm_yes_style = theme.confirm_yes_style.force_styling(color);
            theme.confirm_no_style = theme.confirm_no_style.force_styling(color);
            for default in [None, Some(true), Some(false)] {
                let mut confirm = Confirm::with_theme(&theme);
                if let Some(value) = default {
                    confirm = confirm.default(value);
                }
                let items = choices();
                let state = confirm.state(true, &items);
                let prompt = PromptMetadata {
                    question: "Question".into(),
                    help: None,
                };
                for position in [ConfirmPosition::Inline, ConfirmPosition::Below] {
                    let layout = PromptLayout {
                        confirm_position: position,
                        keybindings_position: ContextPosition::Hidden,
                        ..Default::default()
                    };
                    let context = render::RenderContext {
                        display_text: None,
                        report: true,
                        prompt: &prompt,
                        layout: &layout,
                        theme: &theme,
                        counter: CounterPosition::None,
                    };
                    // Question (8) + space/marker/space (3) + pair (19) = 30 usable columns.
                    for cols in [30, 31, 32] {
                        let frame =
                            render::frame_configured(&items, &state, &context, 24, cols).unwrap();
                        let plain: Vec<_> = frame
                            .iter()
                            .map(|row| console::strip_ansi_codes(row).replace('\u{a0}', " "))
                            .collect();
                        let below = position == ConfirmPosition::Below || cols == 30;
                        assert_eq!(plain.len(), if below { 2 } else { 1 }, "{plain:?}");
                        let buttons = &plain[usize::from(below)];
                        assert!(
                            buttons.contains("Yes") && buttons.contains("No"),
                            "{plain:?}"
                        );
                        assert_eq!(
                            console::measure_text_width(
                                &buttons.trim_end()[buttons.find("Yes").unwrap()..]
                            ),
                            12
                        );
                        if below {
                            assert!(!plain[0].contains("Yes") && !plain[0].contains("No"));
                        }
                        if color {
                            assert!(frame[usize::from(below)].contains("\x1b[48;5;236m"));
                            assert!(frame.iter().all(|row| !row.contains('\u{1e}')));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn filled_button_frames_fit_narrow_short_and_unicode_terminals() {
        let confirm = Confirm::new().default(false);
        let items = choices();
        let state = confirm.state(true, &items);
        for rows in 1..8 {
            for cols in 1..60 {
                let frame = render::frame(
                    &items,
                    &state,
                    "Question 界",
                    confirm.theme,
                    rows,
                    cols,
                    CounterPosition::None,
                )
                .unwrap();
                assert!(frame.len() <= rows.saturating_sub(1).max(1));
                assert!(
                    frame
                        .iter()
                        .all(|line| console::measure_text_width(line) < cols)
                );
            }
        }
    }
}

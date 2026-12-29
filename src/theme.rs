//! Presets implementing Dialoguer's existing [`Theme`] trait.
//!
//! [`MinimalTheme`] is choisir's default. Its styles are configurable independently;
//! applications can also supply any other Dialoguer theme with `with_theme`.
//! For partial label coloring, set `selected_label_style` to `Style::new()` and
//! override Dialoguer's item hook to format individual parts before delegating
//! the finished label to this preset. Inline console styles are retained.
//!
//! ```no_run
//! use choisir::{MultiSelect, theme::MinimalTheme};
//! let mut theme = MinimalTheme::default();
//! theme.focus_style = console::Style::new().for_stderr().cyan();
//! let services = MultiSelect::new().with_theme(&theme).with_prompt("Services")
//!     .items([(1, "API"), (2, "Worker")]).interact()?;
//! # Ok::<(), choisir::Error>(())
//! ```

use crate::layout::styled_text;
use console::Style;
use dialoguer::theme::Theme;
use std::fmt;

mod decorator;
pub(crate) mod display;
pub use decorator::ThemeDecorator;
pub use display::DisplayRole;

#[cfg(test)]
mod decorator_tests;

pub(crate) static DEFAULT_THEME: MinimalTheme = MinimalTheme::new();

/// Bold questions with blue separators, yellow focus markers, and green values.
///
/// Focus and selection are independent: focusing a row does not recolor its label.
/// Checked rows use `✔`; unchecked rows use neutral `⬚`. Single selections use
/// a focus marker and no checkbox. choisir supplies the outer one-space indent.
/// Yellow search highlights override the base label style only within matches.
///
/// Questions end in `›` while waiting and `·` once answered, including Dialoguer's
/// Confirm and Input prompts. No question-mark prefix or colon is added.
/// Confirmations use padded, filled buttons: a dark-blue focused face, dark-gray
/// unfocused face, green Y and red N. Accepted Yes/No answers retain those colors.
/// Nonbreaking spaces keep the complete pair together whenever it fits an empty row.
/// Below confirmation placement preserves the layout-owned newline and private boundary.
/// Styles target stderr and respect console's color settings.
#[derive(Clone, Debug)]
pub struct MinimalTheme {
    /// Question style (default: bold with the terminal's default foreground).
    pub prompt_style: Style,
    /// Interactive `›` and answered `·` separator style (default: blue).
    pub prompt_suffix_style: Style,
    /// Active `>` marker style (default: yellow).
    pub focus_style: Style,
    /// Checked `✔` style (default: green).
    pub checked_style: Style,
    /// Unchecked `⬚` style (default: terminal foreground).
    pub unchecked_style: Style,
    /// Checked labels and accepted values (default: green).
    /// Set to `Style::new()` when a custom Theme hook colors individual label parts.
    pub selected_label_style: Style,
    /// Unchecked and single-selection labels (default: terminal foreground).
    pub unselected_label_style: Style,
    /// Focused confirmation button face (default: white-bold on dark blue).
    pub confirm_selected_style: Style,
    /// Unfocused confirmation button face (default: white on dark gray).
    pub confirm_unselected_style: Style,
    /// Yes shortcut and accepted affirmative answer (default: green).
    pub confirm_yes_style: Style,
    /// No shortcut and accepted negative answer (default: red).
    pub confirm_no_style: Style,
}

impl MinimalTheme {
    /// Construct the default preset without allocating.
    pub const fn new() -> Self {
        Self {
            prompt_style: Style::new().for_stderr().bold(),
            prompt_suffix_style: Style::new().for_stderr().blue(),
            focus_style: Style::new().for_stderr().yellow(),
            checked_style: Style::new().for_stderr().green(),
            unchecked_style: Style::new().for_stderr(),
            selected_label_style: Style::new().for_stderr().green(),
            unselected_label_style: Style::new().for_stderr(),
            confirm_selected_style: Style::new().for_stderr().white().bold().on_color256(24),
            confirm_unselected_style: Style::new().for_stderr().white().on_color256(236),
            confirm_yes_style: Style::new().for_stderr().green(),
            confirm_no_style: Style::new().for_stderr().red(),
        }
    }

    fn marker(&self, active: bool) -> String {
        if active {
            self.focus_style.apply_to(">").to_string()
        } else {
            " ".into()
        }
    }

    fn confirm_button(&self, yes: bool, active: bool) -> String {
        let face = if active {
            &self.confirm_selected_style
        } else {
            &self.confirm_unselected_style
        };
        let key = if yes {
            self.confirm_yes_style.apply_to("Y")
        } else {
            self.confirm_no_style.apply_to("N")
        };
        // Keep focus visible even when console suppresses styles (for example, NO_COLOR).
        let padding = if active && face.apply_to("").to_string().is_empty() {
            "\u{a0}›\u{a0}"
        } else {
            "\u{a0}\u{a0}\u{a0}"
        };
        let label = if yes {
            format!("{padding}{key}es\u{a0}\u{a0}\u{a0}")
        } else {
            format!("{padding}{key}o\u{a0}\u{a0}\u{a0}\u{a0}")
        };
        styled_text(face, &label)
    }

    fn heading(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        hint: Option<&str>,
        separator: &str,
    ) -> fmt::Result {
        if !prompt.is_empty() {
            write!(f, "{}", styled_text(&self.prompt_style, prompt))?;
            // Input and Confirm own explicit heading/control boundaries for Below placement.
            if !prompt.ends_with(['\n', crate::layout::CONFIRM_BOUNDARY]) {
                f.write_str(" ")?;
            }
        }
        if let Some(hint) = hint {
            write!(f, "{hint} ")?;
        }
        write!(f, "{}", self.prompt_suffix_style.apply_to(separator))
    }
}

impl Default for MinimalTheme {
    fn default() -> Self {
        Self::new()
    }
}

impl Theme for MinimalTheme {
    fn format_prompt(&self, f: &mut dyn fmt::Write, prompt: &str) -> fmt::Result {
        self.heading(f, prompt, None, "›")
    }

    fn format_input_prompt(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        default: Option<&str>,
    ) -> fmt::Result {
        let hint = default.map(|value| format!("[{value}]"));
        self.heading(f, prompt, hint.as_deref(), "›")?;
        // Dialoguer writes editable input immediately after this prompt.
        f.write_str(" ")
    }

    fn format_input_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        selection: &str,
    ) -> fmt::Result {
        self.format_select_prompt_selection(f, prompt, selection)
    }

    // Fixed width, so the summary never reveals how long the secret is.
    #[cfg(feature = "dialoguer-password")]
    fn format_password_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
    ) -> fmt::Result {
        self.format_input_prompt_selection(f, prompt, "•••")
    }

    fn format_confirm_prompt(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        default: Option<bool>,
    ) -> fmt::Result {
        self.heading(f, prompt, None, "›")?;
        // Nonbreaking padding and gap keep the pair intact regardless of ANSI styling or NO_COLOR.
        write!(
            f,
            " {}\u{a0}{}",
            self.confirm_button(true, default == Some(true)),
            self.confirm_button(false, default == Some(false))
        )
    }

    fn format_confirm_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        selection: Option<bool>,
    ) -> fmt::Result {
        match selection {
            Some(value) => {
                self.heading(f, prompt, None, "·")?;
                let style = if value {
                    &self.confirm_yes_style
                } else {
                    &self.confirm_no_style
                };
                write!(
                    f,
                    " {}",
                    styled_text(style, if value { "Yes" } else { "No" })
                )
            }
            None => self.heading(f, prompt, None, "·"),
        }
    }

    fn format_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        active: bool,
    ) -> fmt::Result {
        write!(
            f,
            "{} {}",
            self.marker(active),
            styled_text(&self.unselected_label_style, text)
        )
    }

    fn format_multi_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        checked: bool,
        active: bool,
    ) -> fmt::Result {
        let (checkbox, label) = if checked {
            (self.checked_style.apply_to("✔"), &self.selected_label_style)
        } else {
            (
                self.unchecked_style.apply_to("⬚"),
                &self.unselected_label_style,
            )
        };
        write!(
            f,
            "{} {} {}",
            self.marker(active),
            checkbox,
            styled_text(label, text)
        )
    }

    fn format_select_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        selection: &str,
    ) -> fmt::Result {
        self.format_multi_select_prompt_selection(f, prompt, &[selection])
    }

    fn format_multi_select_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        selections: &[&str],
    ) -> fmt::Result {
        self.heading(f, prompt, None, "·")?;
        for (index, selection) in selections.iter().enumerate() {
            f.write_str(if index == 0 { " " } else { ", " })?;
            f.write_str(&styled_text(&self.selected_label_style, selection))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forced() -> MinimalTheme {
        let theme = MinimalTheme::new();
        MinimalTheme {
            prompt_style: theme.prompt_style.force_styling(true),
            prompt_suffix_style: theme.prompt_suffix_style.force_styling(true),
            focus_style: theme.focus_style.force_styling(true),
            checked_style: theme.checked_style.force_styling(true),
            unchecked_style: theme.unchecked_style.force_styling(true),
            selected_label_style: theme.selected_label_style.force_styling(true),
            unselected_label_style: theme.unselected_label_style.force_styling(true),
            confirm_selected_style: theme.confirm_selected_style.force_styling(true),
            confirm_unselected_style: theme.confirm_unselected_style.force_styling(true),
            confirm_yes_style: theme.confirm_yes_style.force_styling(true),
            confirm_no_style: theme.confirm_no_style.force_styling(true),
        }
    }

    #[test]
    fn selection_and_focus_have_independent_colors_and_aligned_columns() {
        let theme = forced();
        for checked in [false, true] {
            for active in [false, true] {
                let mut output = String::new();
                theme
                    .format_multi_select_prompt_item(&mut output, "value", checked, active)
                    .unwrap();
                let marker = if active {
                    theme.focus_style.apply_to(">").to_string()
                } else {
                    " ".into()
                };
                let checkbox = if checked {
                    theme.checked_style.apply_to("✔").to_string()
                } else {
                    "⬚".into()
                };
                let label = if checked {
                    theme.selected_label_style.apply_to("value").to_string()
                } else {
                    "value".into()
                };
                assert_eq!(output, format!("{marker} {checkbox} {label}"));
                assert_eq!(
                    console::strip_ansi_codes(&output),
                    format!(
                        "{} {} value",
                        if active { ">" } else { " " },
                        if checked { "✔" } else { "⬚" }
                    )
                );
            }
        }
    }

    #[test]
    fn bold_questions_end_with_a_separately_styled_blue_chevron() {
        let theme = forced();
        let mut output = String::new();
        theme
            .format_multi_select_prompt(&mut output, "Services")
            .unwrap();
        assert_eq!(
            output,
            format!(
                "{} \x1b[34m›\x1b[0m",
                theme.prompt_style.apply_to("Services")
            )
        );
        output.clear();
        theme.format_select_prompt(&mut output, "Services").unwrap();
        assert_eq!(console::strip_ansi_codes(&output), "Services ›");
        output.clear();
        theme.format_sort_prompt(&mut output, "Services").unwrap();
        assert_eq!(console::strip_ansi_codes(&output), "Services ›");
        output.clear();
        theme.format_prompt(&mut output, "").unwrap();
        assert_eq!(console::strip_ansi_codes(&output), "›");
    }

    #[test]
    fn single_selection_focus_changes_the_marker_instead_of_the_label() {
        let theme = forced();
        for active in [false, true] {
            let mut output = String::new();
            theme
                .format_select_prompt_item(&mut output, "value", active)
                .unwrap();
            assert!(output.ends_with(" value"));
            assert_eq!(
                console::strip_ansi_codes(&output),
                if active { "> value" } else { "  value" }
            );
        }
    }

    #[test]
    fn checked_unicode_labels_resume_green_after_yellow_search_matches() {
        let theme = forced();
        let yellow = Style::new()
            .yellow()
            .force_styling(true)
            .apply_to("ï")
            .to_string();
        let label = format!("na{yellow}ve terminé");
        let mut output = String::new();
        theme
            .format_multi_select_prompt_item(&mut output, &label, true, false)
            .unwrap();
        assert!(output.contains(&yellow));
        assert!(output.contains("\x1b[0m\x1b[32mve terminé"));
        assert_eq!(console::strip_ansi_codes(&output), "  ✔ naïve terminé");
    }

    #[test]
    fn accepted_values_are_green_and_the_question_remains_bold() {
        let theme = forced();
        let mut output = String::new();
        theme
            .format_multi_select_prompt_selection(&mut output, "Services", &["API", "Worker"])
            .unwrap();
        assert_eq!(
            output,
            format!(
                "{} {} {}, {}",
                theme.prompt_style.apply_to("Services"),
                theme.prompt_suffix_style.apply_to("·"),
                theme.selected_label_style.apply_to("API"),
                theme.selected_label_style.apply_to("Worker")
            )
        );
        output.clear();
        theme
            .format_select_prompt_selection(&mut output, "", "API")
            .unwrap();
        assert_eq!(
            output,
            format!(
                "{} {}",
                theme.prompt_suffix_style.apply_to("·"),
                theme.selected_label_style.apply_to("API")
            )
        );
    }

    #[test]
    fn input_and_confirm_prompts_share_bold_questions_and_blue_separators() {
        let theme = forced();
        let question = "\x1b[1mQuestion\x1b[0m";
        let mut output = String::new();
        for (default, hint) in [(None, ""), (Some("value"), "[value] ")] {
            output.clear();
            theme
                .format_input_prompt(&mut output, "Question", default)
                .unwrap();
            assert_eq!(output, format!("{question} {hint}\x1b[34m›\x1b[0m "));
        }
        for default in [None, Some(true), Some(false)] {
            output.clear();
            theme
                .format_confirm_prompt(&mut output, "Question", default)
                .unwrap();
            assert!(output.starts_with(&format!("{question} \x1b[34m›\x1b[0m ")));
            assert!(output.contains("\x1b[32mY\x1b[0m") && output.contains("\x1b[31mN\x1b[0m"));
            assert!(!console::strip_ansi_codes(&output).contains(['[', ']']));
            assert_eq!(output.contains("\x1b[48;5;24m"), default.is_some());
        }
        output.clear();
        theme
            .format_input_prompt_selection(&mut output, "Question", "value")
            .unwrap();
        assert_eq!(
            output,
            format!("{question} \x1b[34m·\x1b[0m \x1b[32mvalue\x1b[0m")
        );
        for (value, answer, color) in [(true, "Yes", 32), (false, "No", 31)] {
            output.clear();
            theme
                .format_confirm_prompt_selection(&mut output, "Question", Some(value))
                .unwrap();
            assert_eq!(
                output,
                format!("{question} \x1b[34m·\x1b[0m \x1b[{color}m{answer}\x1b[0m")
            );
        }
        output.clear();
        theme
            .format_confirm_prompt_selection(&mut output, "Question", None)
            .unwrap();
        assert_eq!(console::strip_ansi_codes(&output), "Question ·");
        output.clear();
        theme
            .format_sort_prompt_selection(&mut output, "Question", &["value"])
            .unwrap();
        assert_eq!(
            output,
            format!("{question} \x1b[34m·\x1b[0m \x1b[32mvalue\x1b[0m")
        );
    }

    #[cfg(feature = "dialoguer-password")]
    #[test]
    fn an_accepted_password_is_summarized_as_three_green_bullets() {
        let theme = forced();
        let mut output = String::new();
        theme
            .format_password_prompt_selection(&mut output, "Token")
            .unwrap();
        assert_eq!(
            output,
            format!(
                "{} \x1b[34m·\x1b[0m \x1b[32m•••\x1b[0m",
                theme.prompt_style.apply_to("Token")
            )
        );
    }

    #[test]
    fn confirmation_buttons_have_equal_width_and_a_text_focus_fallback_without_styles() {
        let mut theme = MinimalTheme::new();
        theme.confirm_selected_style = Style::new();
        theme.confirm_unselected_style = Style::new();
        theme.confirm_yes_style = Style::new();
        theme.confirm_no_style = Style::new();
        for (yes, active, visible) in [
            (true, true, " › Yes   "),
            (false, true, " › No    "),
            (true, false, "   Yes   "),
        ] {
            let button = theme.confirm_button(yes, active);
            assert!(!button.contains(' '));
            assert!(button.contains('\u{a0}'));
            assert_eq!(button.replace('\u{a0}', " "), visible);
            assert_eq!(console::measure_text_width(&button), 9);
        }
        assert_eq!(
            theme.confirm_button(true, true).chars().count(),
            theme.confirm_button(false, true).chars().count()
        );
    }
}

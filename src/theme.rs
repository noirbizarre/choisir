//! Selection-focused presets implementing Dialoguer's existing [`Theme`] trait.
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

use console::Style;
use dialoguer::theme::Theme;
use std::fmt;

/// Bold questions with a blue `›`, a yellow focus marker, and green checked values.
///
/// Focus and selection are independent: focusing a row does not recolor its label.
/// Checked rows use `✔`; unchecked rows use neutral `⬚`. Single selections use
/// a focus marker and no checkbox. choisir supplies the outer one-space indent.
/// Yellow search highlights override the base label style only within matches.
///
/// Styles target stderr and respect console's color settings. Other Dialoguer
/// prompt hooks inherit the trait defaults; this preset specializes selections.
#[derive(Clone, Debug)]
pub struct MinimalTheme {
    /// Question style (default: bold).
    pub prompt_style: Style,
    /// Trailing `›` style for an interactive question (default: blue).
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
        }
    }

    fn marker(&self, active: bool) -> String {
        if active {
            self.focus_style.apply_to(">").to_string()
        } else {
            " ".into()
        }
    }
}

impl Default for MinimalTheme {
    fn default() -> Self {
        Self::new()
    }
}

fn styled_text(style: &Style, text: &str) -> String {
    let empty = style.apply_to("").to_string();
    let Some(prefix) = empty.strip_suffix("\x1b[0m") else {
        return text.into();
    };
    // console wraps text but does not restore outer styles after an inner reset.
    // Reapply the base after console-generated resets without changing inline styles themselves.
    let text = text.replace("\x1b[0m", &format!("\x1b[0m{prefix}"));
    style.apply_to(text).to_string()
}

impl Theme for MinimalTheme {
    fn format_prompt(&self, f: &mut dyn fmt::Write, prompt: &str) -> fmt::Result {
        if prompt.is_empty() {
            return Ok(());
        }
        write!(
            f,
            "{} {}",
            styled_text(&self.prompt_style, prompt),
            self.prompt_suffix_style.apply_to("›")
        )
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
        if !prompt.is_empty() {
            // The chevron signals an interactive question, not an accepted answer.
            f.write_str(&styled_text(&self.prompt_style, prompt))?;
            f.write_str(": ")?;
        }
        for (index, selection) in selections.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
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
        theme.format_prompt(&mut output, "").unwrap();
        assert!(output.is_empty());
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
                "{}: {}, {}",
                theme.prompt_style.apply_to("Services"),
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
            theme.selected_label_style.apply_to("API").to_string()
        );
    }
}

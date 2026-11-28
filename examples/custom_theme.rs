use choisir::{MultiSelect, theme::MinimalTheme};
use console::Style;
use dialoguer::theme::Theme;
use std::fmt;

struct AnnotatedTheme {
    base: MinimalTheme,
    selected_name: Style,
    annotation: Style,
}

impl Default for AnnotatedTheme {
    fn default() -> Self {
        Self {
            base: MinimalTheme {
                // The wrapper colors label parts; the base still owns markers and checkboxes.
                selected_label_style: Style::new(),
                unselected_label_style: Style::new(),
                ..Default::default()
            },
            selected_name: Style::new().for_stderr().green(),
            annotation: Style::new().for_stderr().dim().italic(),
        }
    }
}

impl AnnotatedTheme {
    fn label(&self, text: &str, checked: bool) -> String {
        let (name, annotation) = text.split_once(" — ").unwrap_or((text, ""));
        let name = if checked {
            self.selected_name.apply_to(name).to_string()
        } else {
            name.into()
        };
        if annotation.is_empty() {
            name
        } else {
            format!("{name} — {}", self.annotation.apply_to(annotation))
        }
    }
}

impl Theme for AnnotatedTheme {
    fn format_prompt(&self, f: &mut dyn fmt::Write, prompt: &str) -> fmt::Result {
        self.base.format_prompt(f, prompt)
    }

    fn format_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        active: bool,
    ) -> fmt::Result {
        self.base
            .format_select_prompt_item(f, &self.label(text, false), active)
    }

    fn format_multi_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        checked: bool,
        active: bool,
    ) -> fmt::Result {
        self.base
            .format_multi_select_prompt_item(f, &self.label(text, checked), checked, active)
    }

    // Trait implementations do not forward automatically: keep accepted answers consistent too.
    fn format_select_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        selection: &str,
    ) -> fmt::Result {
        self.base
            .format_select_prompt_selection(f, prompt, &self.label(selection, true))
    }

    fn format_multi_select_prompt_selection(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        selections: &[&str],
    ) -> fmt::Result {
        let labels: Vec<_> = selections
            .iter()
            .map(|text| self.label(text, true))
            .collect();
        let refs: Vec<_> = labels.iter().map(String::as_str).collect();
        self.base
            .format_multi_select_prompt_selection(f, prompt, &refs)
    }
}

fn main() -> choisir::Result<()> {
    let theme = AnnotatedTheme::default();
    let services = MultiSelect::new()
        .with_theme(&theme)
        .with_prompt("Enable services")
        .items([
            (1, "API — serves HTTP requests"),
            (2, "Worker — processes queued jobs"),
            (3, "Metrics — collects service statistics"),
        ])
        .defaults(&[0])
        .min(1)
        .interact()?;
    println!("Service IDs: {services:?}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_label_coloring_retains_annotations_and_the_presets_focus_marker() {
        for annotation in [
            Style::new().dim().italic(),
            Style::new().cyan().underlined(),
        ] {
            let mut theme = AnnotatedTheme::default();
            theme.base.focus_style = theme.base.focus_style.force_styling(true);
            theme.base.checked_style = theme.base.checked_style.force_styling(true);
            theme.selected_name = theme.selected_name.force_styling(true);
            theme.annotation = annotation.force_styling(true);
            for checked in [false, true] {
                let mut output = String::new();
                theme
                    .format_multi_select_prompt_item(
                        &mut output,
                        "API — serves HTTP requests",
                        checked,
                        true,
                    )
                    .unwrap();
                let name = if checked {
                    theme.selected_name.apply_to("API").to_string()
                } else {
                    "API".into()
                };
                let detail = theme
                    .annotation
                    .apply_to("serves HTTP requests")
                    .to_string();
                assert!(output.starts_with(&theme.base.focus_style.apply_to(">").to_string()));
                assert!(output.ends_with(&format!("{name} — {detail}")));
                assert!(!output.split_once(" — ").unwrap().1.contains("\x1b[32m"));
                assert_eq!(
                    console::strip_ansi_codes(&output),
                    format!(
                        "> {} API — serves HTTP requests",
                        if checked { "✔" } else { "⬚" }
                    )
                );
            }
        }
    }

    #[test]
    fn accepted_answers_keep_partial_label_formatting_instead_of_recoloring_everything() {
        let mut theme = AnnotatedTheme::default();
        theme.selected_name = theme.selected_name.force_styling(true);
        theme.annotation = theme.annotation.force_styling(true);
        let mut output = String::new();
        theme
            .format_multi_select_prompt_selection(
                &mut output,
                "Services",
                &["API — serves HTTP requests"],
            )
            .unwrap();
        assert!(output.ends_with(&format!(
            "{} — {}",
            theme.selected_name.apply_to("API"),
            theme.annotation.apply_to("serves HTTP requests")
        )));
        assert_eq!(
            console::strip_ansi_codes(&output),
            "Services · API — serves HTTP requests"
        );
    }
}

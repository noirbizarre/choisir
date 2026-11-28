use choisir::{CounterPosition, MultiSelect, SearchMode, Select, theme::MinimalTheme};
use dialoguer::theme::Theme;
use std::fmt;

struct ApplicationReports(MinimalTheme);

impl Theme for ApplicationReports {
    fn format_prompt(&self, f: &mut dyn fmt::Write, prompt: &str) -> fmt::Result {
        self.0.format_prompt(f, prompt)
    }

    fn format_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        active: bool,
    ) -> fmt::Result {
        self.0.format_select_prompt_item(f, text, active)
    }

    fn format_multi_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        checked: bool,
        active: bool,
    ) -> fmt::Result {
        self.0
            .format_multi_select_prompt_item(f, text, checked, active)
    }

    fn format_error(&self, f: &mut dyn fmt::Write, text: &str) -> fmt::Result {
        self.0.format_error(f, text)
    }

    // These hooks deliberately fail: report(false) must skip formatting, not merely discard output.
    fn format_select_prompt_selection(
        &self,
        _: &mut dyn fmt::Write,
        _: &str,
        _: &str,
    ) -> fmt::Result {
        Err(fmt::Error)
    }

    fn format_multi_select_prompt_selection(
        &self,
        _: &mut dyn fmt::Write,
        _: &str,
        _: &[&str],
    ) -> fmt::Result {
        Err(fmt::Error)
    }
}

fn main() -> choisir::Result<()> {
    let theme = ApplicationReports(MinimalTheme::new());
    let repository = Select::new()
        .with_theme(&theme)
        .with_prompt("Repository")
        .with_help("An intermediate choice, without an accepted-answer summary")
        .item_with_description("work", "Work", "Shared repository")
        .item_with_description("personal", "Personal", "Private workspace")
        .report(false)
        .interact()?;

    let checks = MultiSelect::new()
        .with_theme(&theme)
        .with_prompt("Checks")
        .with_help("Choose at least one; type to filter")
        .item_with_description("fmt", "Formatting", "Check source layout")
        .item_with_description("clippy", "Lint", "Check code quality")
        .item_with_description("test", "Tests", "Run the test suite")
        .search(SearchMode::Typeahead)
        .min(1)
        .max(2)
        .counter(CounterPosition::Footer)
        .report(false)
        .interact()?;

    // Application-owned output is independent of the library's accepted-answer reporting.
    println!("Repository: {repository}; checks: {checks:?}");
    Ok(())
}

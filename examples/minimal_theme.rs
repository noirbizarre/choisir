use choisir::{MultiSelect, SearchMode, theme::MinimalTheme};

fn main() -> choisir::Result<()> {
    // This is also the default; supplying it explicitly makes its styles customizable.
    let theme = MinimalTheme::default();
    let services = MultiSelect::new()
        .with_theme(&theme)
        .with_prompt("Enable services")
        .items([(1, "API"), (2, "Worker"), (3, "Scheduler"), (4, "Metrics")])
        .defaults(&[0])
        .search(SearchMode::Typeahead)
        .min(1)
        .max(2)
        .interact()?;
    println!("Service IDs: {services:?}");
    Ok(())
}

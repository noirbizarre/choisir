use choisir::{ContextPosition, CounterPosition, MultiSelect, PromptLayout, SearchMode};

fn main() -> choisir::Result<()> {
    let services = MultiSelect::new()
        .with_prompt("Enable services")
        .with_help("Search changes visibility, not your selections")
        .layout(PromptLayout {
            help_position: ContextPosition::Below,
            constraint_hints_position: ContextPosition::Footer,
            ..Default::default()
        })
        .counter(CounterPosition::Prompt)
        .items([(1, "API"), (2, "Worker"), (3, "Scheduler"), (4, "Metrics")])
        .defaults(&[0])
        .min(1)
        .max(2)
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("Service IDs: {services:?}");
    Ok(())
}

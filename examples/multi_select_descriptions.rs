use choisir::{
    ContextPosition, CounterPosition, DescriptionPosition, MultiSelect, PromptLayout, SearchMode,
};

fn main() -> choisir::Result<()> {
    let services = MultiSelect::new()
        .with_prompt("Enable services")
        .with_help("Search filters labels; selected services stay checked")
        .layout(PromptLayout {
            help_position: ContextPosition::Below,
            description_position: DescriptionPosition::Inline,
            constraint_hints_position: ContextPosition::Footer,
            ..Default::default()
        })
        .counter(CounterPosition::Prompt)
        .item_with_description(1, "API", "Handles HTTP requests")
        .item_with_description(2, "Worker", "Processes queued jobs")
        .item_with_description(3, "Scheduler", "Triggers recurring work")
        .item_with_description(4, "Metrics", "Collects service statistics")
        .defaults(&[0])
        .min(1)
        .max(2)
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("Service IDs in input order: {services:?}");
    Ok(())
}

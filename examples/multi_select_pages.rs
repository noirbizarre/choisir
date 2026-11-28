use choisir::{CounterPosition, MultiSelect, SearchFields, SearchMode};

fn main() -> choisir::Result<()> {
    let mut selection = MultiSelect::new()
        .with_prompt("Services")
        .with_help("Select across pages, or type worker to filter descriptions")
        .page_navigation(true)
        .search(SearchMode::Typeahead)
        .search_fields(SearchFields::LabelAndDescription)
        .counter(CounterPosition::Footer);
    for id in 0..30 {
        let description = if id % 10 == 5 {
            "Background worker"
        } else {
            "HTTP endpoint"
        };
        selection = selection.item_with_description(id, format!("Service {id:02}"), description);
    }
    println!("Selected: {:?}", selection.interact()?);
    Ok(())
}

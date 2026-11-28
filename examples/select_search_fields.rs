use choisir::{DescriptionPosition, PromptLayout, SearchFields, SearchMode, Select};

fn main() -> choisir::Result<()> {
    let service = Select::new()
        .with_prompt("Search labels or descriptions")
        .with_help("Try HTTP or Redis")
        .item_with_description(1, "API", "Public HTTP endpoint")
        .item_with_description(2, "Worker", "Background job processing")
        .item_with_description(3, "Cache", "Redis cache storage")
        .item_with_description(4, "HTTP logs", "HTTP request history")
        .search(SearchMode::Typeahead)
        .search_fields(SearchFields::LabelAndDescription)
        .layout(PromptLayout {
            description_position: DescriptionPosition::Inline,
            ..Default::default()
        })
        .interact()?;
    println!("Service: {service}");
    Ok(())
}

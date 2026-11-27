use choisir::{SearchMode, Select};

fn main() -> choisir::Result<()> {
    let city = Select::new()
        .with_prompt("Destination")
        .items([(1, "Paris"), (2, "Berlin"), (3, "Porto"), (4, "Prague")])
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("City ID: {city}");
    Ok(())
}

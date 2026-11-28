use choisir::{SearchMode, Select};

fn main() -> choisir::Result<()> {
    let service = Select::new()
        .with_prompt("Vim navigation")
        .items([("api", "API"), ("worker", "Worker"), ("metrics", "Metrics")])
        .vim_navigation(true)
        .interact()?;
    println!("Service: {service}");

    let city = Select::new()
        .with_prompt("Search keeps j/k")
        .items([("paris", "Paris"), ("jaipur", "Jaipur"), ("kyoto", "Kyoto")])
        .vim_navigation(true)
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("City: {city}");
    Ok(())
}

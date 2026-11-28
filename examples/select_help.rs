use choisir::{SearchMode, Select};

fn main() -> choisir::Result<()> {
    let package = Select::new()
        .with_prompt("Package")
        .with_help("Choose the terminal package to include")
        .items([(1, "console"), (2, "dialoguer"), (3, "choisir")])
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("Package ID: {package}");
    Ok(())
}

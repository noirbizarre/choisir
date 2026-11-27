use choisir::{MultiSelect, SearchMode};

fn main() -> choisir::Result<()> {
    let packages = MultiSelect::new()
        .with_prompt("Packages")
        .items([
            (1, "console"),
            (2, "dialoguer"),
            (3, "choisir"),
            (4, "frizbee"),
        ])
        .search(SearchMode::Fuzzy)
        .defaults(&[0])
        .interact()?;
    println!("Package IDs: {packages:?}");
    Ok(())
}

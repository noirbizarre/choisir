use choisir::{CounterPosition, MultiSelect, SearchMode};

fn main() -> choisir::Result<()> {
    let files = MultiSelect::new()
        .with_prompt("Files (Ctrl+A inverts even hidden items)")
        .items([
            (1, "src/lib.rs"),
            (2, "src/error.rs"),
            (3, "README.md"),
            (4, "Cargo.toml"),
        ])
        .search(SearchMode::Typeahead)
        .defaults(&[0])
        .counter(CounterPosition::Footer)
        .interact()?;
    println!("File IDs in input order: {files:?}");
    Ok(())
}

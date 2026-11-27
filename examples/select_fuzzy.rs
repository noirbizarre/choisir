use choisir::{SearchMode, Select};

fn main() -> choisir::Result<()> {
    let command = Select::new()
        .with_prompt("Command")
        .items([
            (1, "git status"),
            (2, "git switch"),
            (3, "cargo test"),
            (4, "cargo build"),
        ])
        .search(SearchMode::Fuzzy)
        .interact()?;
    println!("Command ID: {command}");
    Ok(())
}

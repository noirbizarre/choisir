use choisir::{DescriptionPosition, PromptLayout, SearchMode, Select};

#[derive(Debug)]
enum ProjectShape {
    Binary,
    Library,
    Both,
    Workspace,
}

fn main() -> choisir::Result<()> {
    let shape = Select::new()
        .with_prompt("Project shape")
        .with_help("Type to filter project shape labels")
        .layout(PromptLayout {
            description_position: DescriptionPosition::Inline,
            ..Default::default()
        })
        .item_with_description(
            ProjectShape::Binary,
            "Binary only",
            "src/main.rs and CLI modules, no library crate",
        )
        .item_with_description(
            ProjectShape::Library,
            "Library only",
            "src/lib.rs, no binary, no CLI dependencies and no binary packaging configuration",
        )
        .item_with_description(
            ProjectShape::Both,
            "Library + binary",
            "A public library and a thin CLI over it",
        )
        .item_with_description(
            ProjectShape::Workspace,
            "Cargo workspace",
            "A virtual manifest: no root src/, add member crates by hand",
        )
        .default(2)
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("Selected: {shape:?}");
    Ok(())
}

use choisir::{DescriptionPosition, PromptLayout, Select};
use console::Style;

fn main() -> choisir::Result<()> {
    let inline = PromptLayout {
        description_position: DescriptionPosition::Inline,
        ..Default::default()
    };
    let cases = [
        ("Below descriptions", PromptLayout::default(), false),
        ("Inline descriptions", inline.clone(), false),
        (
            "Custom descriptions",
            PromptLayout {
                description_style: Style::new().for_stderr().cyan().dim(),
                description_separator: " — ".into(),
                ..inline.clone()
            },
            false,
        ),
        ("Horizontal request (vertical fallback)", inline, true),
        ("Legacy descriptions", PromptLayout::legacy(), false),
    ];
    for (question, layout, horizontal) in cases {
        let mut select = Select::new()
            .with_prompt(question)
            .with_help("Descriptions are not searched or reported")
            .layout(layout)
            .item_with_description(
                1,
                "Binary only",
                "src/main.rs and CLI modules, no library crate",
            )
            .item_with_description(
                2,
                "Library only",
                "src/lib.rs, no binary, no CLI dependencies and no binary packaging configuration",
            )
            .item_with_description(
                3,
                "Library + binary",
                "A public library and a thin CLI over it",
            )
            .item_with_description(
                4,
                "Cargo workspace",
                "A virtual manifest: no root src/, add member crates by hand",
            )
            .default(2);
        if horizontal {
            select = select.inline();
        }
        select.interact()?;
    }
    Ok(())
}

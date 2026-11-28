use choisir::{ContextPosition, PromptLayout, Select};
use console::Style;

fn main() -> choisir::Result<()> {
    let layouts = [
        ("Inline help", PromptLayout::default()),
        (
            "Above help",
            PromptLayout {
                help_position: ContextPosition::Above,
                ..Default::default()
            },
        ),
        (
            "Below help",
            PromptLayout {
                help_position: ContextPosition::Below,
                ..Default::default()
            },
        ),
        (
            "Footer help",
            PromptLayout {
                help_position: ContextPosition::Footer,
                ..Default::default()
            },
        ),
        (
            "Custom help",
            PromptLayout {
                help_style: Style::new().for_stderr().cyan().dim(),
                help_separator: " | ".into(),
                ..Default::default()
            },
        ),
        (
            "Question only",
            PromptLayout {
                help_position: ContextPosition::Hidden,
                keybindings_position: ContextPosition::Hidden,
                ..Default::default()
            },
        ),
        ("Legacy", PromptLayout::legacy()),
    ];
    for (question, layout) in layouts {
        Select::new()
            .with_prompt(question)
            .with_help("Saved as your preferred destination")
            .layout(layout)
            .items([(1, "Paris"), (2, "Berlin"), (3, "Porto")])
            .interact()?;
    }
    Ok(())
}

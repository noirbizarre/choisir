use choisir::{DefaultDisplay, Input, InputPosition, PromptLayout};

fn main() -> choisir::Result<()> {
    let cases = [
        ("Auto without help", None, PromptLayout::default()),
        (
            "Auto with help",
            Some("Owner of the GitHub repository"),
            PromptLayout::default(),
        ),
        (
            "Forced inline",
            Some("Owner of the GitHub repository"),
            PromptLayout {
                input_position: InputPosition::Inline,
                ..Default::default()
            },
        ),
        (
            "Forced below",
            None,
            PromptLayout {
                input_position: InputPosition::Below,
                ..Default::default()
            },
        ),
        (
            "Hint display",
            None,
            PromptLayout {
                input_default_display: DefaultDisplay::Hint,
                ..Default::default()
            },
        ),
        (
            "Legacy",
            Some("Owner of the GitHub repository"),
            PromptLayout::legacy(),
        ),
    ];
    for (question, help, layout) in cases {
        let mut input = Input::new()
            .with_prompt(question)
            .default("noirbizarre".to_owned())
            .layout(layout);
        if let Some(help) = help {
            input = input.with_help(help);
        }
        input.interact()?;
    }
    Ok(())
}

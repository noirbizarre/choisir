use choisir::{Confirm, ConfirmPosition, ContextPosition, PromptLayout};

fn main() -> choisir::Result<()> {
    let cases = [
        (
            "Inline without help",
            None,
            ConfirmPosition::Inline,
            ContextPosition::Inline,
        ),
        (
            "Inline with help",
            Some("Add a GitHub Actions workflow"),
            ConfirmPosition::Inline,
            ContextPosition::Inline,
        ),
        (
            "Below without help",
            None,
            ConfirmPosition::Below,
            ContextPosition::Inline,
        ),
        (
            "Below with help",
            Some("Add a GitHub Actions workflow"),
            ConfirmPosition::Below,
            ContextPosition::Inline,
        ),
        (
            "Apply the selected configuration changes to every service in this workspace?",
            None,
            ConfirmPosition::Inline,
            ContextPosition::Inline,
        ),
        (
            "Below context",
            Some("Help stays above the buttons"),
            ConfirmPosition::Below,
            ContextPosition::Below,
        ),
    ];
    for (question, help, confirm_position, help_position) in cases {
        let mut confirm =
            Confirm::new()
                .with_prompt(question)
                .default(false)
                .layout(PromptLayout {
                    confirm_position,
                    help_position,
                    ..Default::default()
                });
        if let Some(help) = help {
            confirm = confirm.with_help(help);
        }
        let answer = confirm.interact_opt()?;
        println!("Confirmed: {answer:?}");
    }
    Ok(())
}

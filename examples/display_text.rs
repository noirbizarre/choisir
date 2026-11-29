use choisir::{
    Confirm, ConfirmPosition, CounterPosition, Input, InputPosition, PromptLayout, SearchMode,
    Select,
    theme::{DisplayRole, MinimalTheme, ThemeDecorator},
};

fn main() -> choisir::Result<()> {
    // Abbreviation is application policy; the library neither knows this prefix nor edits stored values.
    let home = String::from("/home/demo");
    let display = |role, text: &str| match role {
        DisplayRole::Question | DisplayRole::OptionLabel | DisplayRole::DefaultPreview => {
            text.replace(&home, "~")
        }
        DisplayRole::AcceptedAnswer => format!("accepted {}", text.replace(&home, "~")),
        _ => text.to_owned(),
    };
    let base = MinimalTheme::new();
    let theme = ThemeDecorator::new(&base);
    let project = Select::new()
        .with_theme(&theme)
        .display_text(&display)
        .with_prompt(format!("Open {home}/projects"))
        .with_help("Try demo (original text), then beta")
        .item(1, format!("{home}/projects/alpha"))
        .item(2, format!("{home}/projects/beta"))
        .search(SearchMode::Typeahead)
        .interact()?;
    println!("Project ID: {project}");

    let directory = Input::with_theme(&theme)
        .display_text(&display)
        .with_prompt(format!("Directory under {home}"))
        .default(format!("{home}/projects"))
        .counter(CounterPosition::Prompt)
        .layout(PromptLayout {
            input_position: InputPosition::Below,
            ..Default::default()
        })
        .validate_with(|value: &String| {
            if value.starts_with(&home) {
                Ok(())
            } else {
                Err("Use the full original path")
            }
        })
        .interact()?;
    println!("Directory value: {directory}");

    let confirmed = Confirm::with_theme(&theme)
        .display_text(&display)
        .with_prompt(format!("Continue with {directory}"))
        .with_help("Yes/No wording still belongs to the theme")
        .layout(PromptLayout {
            confirm_position: ConfirmPosition::Below,
            ..Default::default()
        })
        .default(false)
        .interact_opt()?;
    println!("Continue: {confirmed:?}");
    Ok(())
}

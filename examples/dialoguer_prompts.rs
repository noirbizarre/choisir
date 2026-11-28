use choisir::theme::MinimalTheme;
use dialoguer::{Confirm, Input};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Dialoguer still owns the prompts; the same theme supplies their presentation.
    let theme = MinimalTheme::default();
    let service: String = Input::with_theme(&theme)
        .with_prompt("Service name")
        .default("api".into())
        .interact_text()?;
    let enabled = Confirm::with_theme(&theme)
        .with_prompt("Enable service")
        .default(true)
        .interact()?;
    println!("Service: {service}; enabled: {enabled}");
    Ok(())
}

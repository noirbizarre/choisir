use choisir::{Confirm, theme::MinimalTheme};
use dialoguer::Input;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Share the presentation between Dialoguer's Input and choisir's arrow-enabled Confirm.
    let theme = MinimalTheme::default();
    let service: String = Input::with_theme(&theme)
        .with_prompt("Service name")
        .default("api".into())
        .interact_text()?;
    let enabled: bool = Confirm::with_theme(&theme)
        .with_prompt("Enable service")
        .default(true)
        .interact()?;
    println!("Service: {service}; enabled: {enabled}");
    Ok(())
}

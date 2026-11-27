use choisir::Select;
use dialoguer::{Confirm, theme::Theme};

struct DeployTheme;

// Confirm still owns input handling; only its presentation is customized.
impl Theme for DeployTheme {
    fn format_confirm_prompt(
        &self,
        f: &mut dyn std::fmt::Write,
        prompt: &str,
        _: Option<bool>,
    ) -> std::fmt::Result {
        write!(f, "{prompt} [y: Deploy / n: Keep local] ")
    }
    fn format_confirm_prompt_selection(
        &self,
        f: &mut dyn std::fmt::Write,
        prompt: &str,
        selection: Option<bool>,
    ) -> std::fmt::Result {
        write!(
            f,
            "{prompt} {}",
            match selection {
                Some(true) => "Deploy",
                Some(false) => "Keep local",
                None => "Cancelled",
            }
        )
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let theme = DeployTheme;
    let target = Select::new()
        .with_theme(&theme)
        .with_prompt("Target")
        .items([("staging", "Staging"), ("production", "Production")])
        .interact()?;
    if Confirm::with_theme(&theme)
        .with_prompt(format!("Deploy to {target}?"))
        .default(false)
        .interact()?
    {
        println!("Deploying to {target}");
    }
    Ok(())
}

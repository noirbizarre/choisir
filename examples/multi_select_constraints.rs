use choisir::MultiSelect;

fn main() -> choisir::Result<()> {
    let theme = dialoguer::theme::ColorfulTheme::default();
    let services = MultiSelect::new()
        .with_theme(&theme)
        .with_prompt("Enable services")
        .items([(1, "API"), (2, "Worker"), (3, "Scheduler"), (4, "Metrics")])
        .min(2)
        .max(3)
        .interact()?;
    println!("Service IDs: {services:?}");
    Ok(())
}

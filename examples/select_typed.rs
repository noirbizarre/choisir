use choisir::Select;

#[derive(Debug)]
enum Environment {
    Development,
    Staging,
    Production,
}

fn main() -> choisir::Result<()> {
    let environment = Select::new()
        .with_prompt("Deploy to")
        .item_with_description(Environment::Development, "Development", "Local sandbox")
        .item_with_description(Environment::Staging, "Staging", "Preview before publishing")
        .item_with_description(Environment::Production, "Production", "Public service")
        .default(1)
        .interact()?;
    println!("Selected: {environment:?}");
    Ok(())
}

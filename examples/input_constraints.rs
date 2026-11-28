use choisir::{ContextPosition, CounterPosition, Input, PromptLayout};

fn main() -> choisir::Result<()> {
    let name: String = Input::new()
        .with_prompt("Project name")
        .min_length(3)
        .max_length(12)
        .counter(CounterPosition::Footer)
        .layout(PromptLayout {
            constraint_hints_position: ContextPosition::Below,
            ..Default::default()
        })
        .interact()?;
    println!("Project: {name}");

    let port: u16 = Input::new()
        .with_prompt("Port")
        .min_value(1024)
        .max_value(65535)
        .default(8080)
        .layout(PromptLayout {
            constraint_hints_position: ContextPosition::Below,
            ..Default::default()
        })
        .interact()?;
    println!("Port: {port}");
    Ok(())
}

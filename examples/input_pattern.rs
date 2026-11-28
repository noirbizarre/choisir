use choisir::{ContextPosition, CounterPosition, Input, PromptLayout};

fn main() -> choisir::Result<()> {
    let name: String = Input::new()
        .with_prompt("Crate identifier")
        .min_length(3)
        .pattern("[a-z][a-z0-9-]*")
        .counter(CounterPosition::Prompt)
        .layout(PromptLayout {
            constraint_hints_position: ContextPosition::Below,
            ..Default::default()
        })
        .interact()?;
    println!("Identifier: {name}");
    Ok(())
}

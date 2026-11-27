use choisir::{CounterPosition, MultiSelect};

fn main() -> choisir::Result<()> {
    let checks = MultiSelect::new()
        .with_prompt("Checks to run")
        .items([("fmt", "Formatting"), ("lint", "Lint"), ("test", "Tests")])
        .defaults(&[0, 2])
        .counter(CounterPosition::Prompt)
        .interact()?;
    println!("Checks: {checks:?}");
    Ok(())
}

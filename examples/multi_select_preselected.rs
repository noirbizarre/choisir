use choisir::MultiSelect;

fn main() -> choisir::Result<()> {
    let checks = MultiSelect::new()
        .with_prompt("Checks to run")
        .items([("fmt", "Formatting"), ("lint", "Lint"), ("test", "Tests")])
        .defaults(&[0, 2])
        .interact()?;
    println!("Checks: {checks:?}");
    Ok(())
}

use choisir::Confirm;

fn main() -> choisir::Result<()> {
    let answer: bool = Confirm::new()
        .with_prompt("Are you sure?")
        .default(false)
        .interact()?;
    println!("Confirmed: {answer}");
    Ok(())
}

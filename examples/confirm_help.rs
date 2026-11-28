use choisir::Confirm;

fn main() -> choisir::Result<()> {
    let answer = Confirm::new()
        .with_prompt("Publish release?")
        .with_help("The published package will be public")
        .default(false)
        .interact_opt()?;
    println!("Publish: {answer:?}");
    Ok(())
}

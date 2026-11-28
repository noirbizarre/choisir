use choisir::Confirm;

fn main() -> choisir::Result<()> {
    let answer = Confirm::new()
        .with_prompt("Apply changes?")
        .default(false)
        .show_default(false)
        .wait_for_newline(true)
        .report(false)
        .interact_opt()?;
    println!("Answer: {answer:?}");
    Ok(())
}

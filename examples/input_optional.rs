use choisir::Input;

fn main() -> choisir::Result<()> {
    let owner: Option<String> = Input::new()
        .with_prompt("Optional owner")
        .default("noirbizarre".to_owned())
        .report(false)
        .interact_opt()?;
    println!("{owner:?}");
    Ok(())
}

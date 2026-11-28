use choisir::Input;

fn main() -> choisir::Result<()> {
    let owner: String = Input::new()
        .with_prompt("GitHub owner")
        .default("noirbizarre".to_owned())
        .interact()?;
    println!("Owner: {owner}");
    Ok(())
}

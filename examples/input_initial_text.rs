use choisir::Input;

fn main() -> choisir::Result<()> {
    // Prefill is editable content; deleting all of it restores the separate ghost default.
    let value: String = Input::new()
        .with_prompt("Editable value")
        .with_initial_text("edit-me")
        .default("fallback".to_owned())
        .interact_text()?;
    println!("Value: {value}");
    Ok(())
}

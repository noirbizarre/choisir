use choisir::Input;

fn main() -> choisir::Result<()> {
    let name: String = Input::new()
        .with_prompt("Crate name")
        .with_help("Lowercase, dash-separated")
        .default("my-rust-project".to_owned())
        .validate_with(|name: &String| {
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                Ok(())
            } else {
                Err("Use lowercase letters, digits and dashes")
            }
        })
        .interact()?;
    println!("Crate: {name}");
    Ok(())
}

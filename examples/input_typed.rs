use choisir::Input;

fn main() -> choisir::Result<()> {
    let port: u16 = Input::new()
        .with_prompt("Port")
        .default(8080)
        .validate_with(|port: &u16| {
            if *port >= 1024 {
                Ok(())
            } else {
                Err("Use a port of at least 1024")
            }
        })
        .interact()?;
    println!("Port: {port}");
    Ok(())
}

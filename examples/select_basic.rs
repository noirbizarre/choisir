use choisir::Select;

fn main() -> choisir::Result<()> {
    let fruit = Select::new()
        .with_prompt("Pick a fruit")
        .items([("apple", "Apple"), ("pear", "Pear"), ("peach", "Peach")])
        .interact()?;
    println!("Selected: {fruit}");
    Ok(())
}

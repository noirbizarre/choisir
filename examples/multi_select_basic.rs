use choisir::MultiSelect;

fn main() -> choisir::Result<()> {
    let toppings = MultiSelect::new()
        .with_prompt("Pizza toppings")
        .items([(1, "Olives"), (2, "Mushrooms"), (3, "Peppers")])
        .interact()?;
    println!("Topping IDs: {toppings:?}");
    Ok(())
}

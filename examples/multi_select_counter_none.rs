use choisir::{CounterPosition, MultiSelect};

fn main() -> choisir::Result<()> {
    let services = MultiSelect::new()
        .with_prompt("Enable services")
        .items([(1, "API"), (2, "Worker"), (3, "Scheduler"), (4, "Metrics")])
        .min(2)
        .max(3)
        // None is the default: only unmet constraints are displayed.
        .counter(CounterPosition::None)
        .interact()?;
    println!("Service IDs: {services:?}");
    Ok(())
}

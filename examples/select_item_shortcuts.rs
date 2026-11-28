use choisir::{Select, SelectItem};

enum Action {
    Skip,
    Absorb,
    Diff,
}

fn main() -> choisir::Result<()> {
    for writable in [true, false] {
        // Availability and the safe default are application policy; keys travel with complete definitions.
        let mut choices = vec![SelectItem::new(Action::Skip, "Skip").shortcut('s')];
        if writable {
            choices.push(
                SelectItem::new(Action::Absorb, "Absorb")
                    .with_description("Apply the incoming changes")
                    .shortcut('a'),
            );
        }
        choices.push(
            SelectItem::new(Action::Diff, "Diff")
                .with_description("Inspect changes without applying them")
                .shortcut('d'),
        );
        let action = Select::new()
            .with_prompt(if writable {
                "Writable source"
            } else {
                "Read-only source"
            })
            .choices(choices)
            .default(0)
            .interact()?;
        println!(
            "Action: {}",
            match action {
                Action::Skip => "Skip",
                Action::Absorb => "Absorb",
                Action::Diff => "Diff",
            }
        );
    }
    Ok(())
}

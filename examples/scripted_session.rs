use choisir::{
    Confirm, Input, MultiSelect, Select,
    testing::{Dimensions, Key, ScriptSession, ScriptStep},
};

fn main() -> choisir::Result<()> {
    let mut session = ScriptSession::from_steps([
        Key::Char('d').into(),
        ScriptStep::Resize(Dimensions::new(12, 40)?),
        Key::Char('h').into(),
        Key::Char('i').into(),
        Key::Enter.into(),
        Key::Char(' ').into(),
        Key::Enter.into(),
        Key::Char('y').into(),
    ]);
    let action = Select::new()
        .item_with_shortcut(7, "Diff", 'd')
        .interact_with_session(&mut session)?;
    let name: String = Input::new()
        .with_prompt("Name")
        .interact_with_session(&mut session)?;
    let checks = MultiSelect::new()
        .items([(1, "Formatting"), (2, "Tests")])
        .interact_with_session(&mut session)?;
    let confirm = Confirm::new()
        .with_prompt("Continue?")
        .interact_with_session(&mut session)?;
    session.assert_finished()?;
    assert_eq!(action, 7);
    assert_eq!(name, "hi");
    assert_eq!(checks, [1]);
    assert!(confirm);
    println!(
        "Four actual widgets completed without a terminal; {} prompt transcripts captured.",
        session.transcript().len()
    );
    Ok(())
}

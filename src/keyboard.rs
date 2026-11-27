use crate::SearchMode;
use console::Key;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Move(isize),
    Confirm,
    Cancel,
    Escape,
    Backspace,
    Text(char),
    Toggle,
    Invert,
    Ignore,
}

pub(crate) fn decode(key: Key, multiple: bool, search: SearchMode) -> Action {
    match key {
        Key::ArrowUp => Action::Move(-1),
        Key::ArrowDown => Action::Move(1),
        Key::Enter => Action::Confirm,
        Key::CtrlC => Action::Cancel,
        Key::Escape => Action::Escape,
        // Unix console decodes Ctrl+A as Home; Windows can report the control character.
        Key::Home | Key::Char('\u{1}') if multiple => Action::Invert,
        Key::Char(' ') if multiple => Action::Toggle,
        Key::Backspace if search != SearchMode::Disabled => Action::Backspace,
        Key::Char(c) if search != SearchMode::Disabled && !c.is_control() => Action::Text(c),
        _ => Action::Ignore,
    }
}

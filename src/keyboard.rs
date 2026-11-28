use crate::SearchMode;
use console::Key;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InputAction {
    Insert(char),
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Submit,
    Cancel,
    Ignore,
}

pub(crate) fn decode_input(key: Key) -> InputAction {
    match key {
        Key::ArrowLeft => InputAction::Left,
        Key::ArrowRight => InputAction::Right,
        Key::Home | Key::Char('\u{1}') => InputAction::Home,
        Key::End | Key::Char('\u{5}') => InputAction::End,
        Key::Backspace => InputAction::Backspace,
        Key::Del => InputAction::Delete,
        Key::Enter => InputAction::Submit,
        Key::Escape | Key::CtrlC => InputAction::Cancel,
        Key::Char(c) if !c.is_control() => InputAction::Insert(c),
        _ => InputAction::Ignore,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Move(isize),
    Page(isize),
    Confirm,
    Choose(usize),
    Cancel,
    Escape,
    Backspace,
    Text(char),
    Toggle,
    Invert,
    Ignore,
}

pub(crate) fn decode_for_state(key: Key, state: &crate::state::State) -> Action {
    if let Some(confirmation) = &state.confirmation {
        match key {
            Key::Escape | Key::Char('q' | 'Q') => {
                return if confirmation.allow_cancel {
                    Action::Cancel
                } else {
                    Action::Ignore
                };
            }
            _ => {}
        }
    }
    match key {
        Key::Char('j') if state.vim_enabled() => Action::Move(1),
        Key::Char('k') if state.vim_enabled() => Action::Move(-1),
        Key::PageUp if state.pages_enabled() => Action::Page(-1),
        Key::PageDown if state.pages_enabled() => Action::Page(1),
        Key::ArrowLeft if state.inline => Action::Move(-1),
        Key::ArrowRight if state.inline => Action::Move(1),
        Key::Char(c) if !state.multiple && state.search == SearchMode::Disabled => state
            .shortcuts
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(&c))
            .map_or(Action::Ignore, |(_, index)| Action::Choose(*index)),
        _ => decode(key, state.multiple, state.search),
    }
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

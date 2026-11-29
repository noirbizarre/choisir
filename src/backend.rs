use crate::Result;
use console::{Key, Term};
use std::io::Write;

/// The widget that owns one interaction in a scripted transcript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PromptKind {
    /// Typed single-line text input.
    Input,
    /// Single selection.
    Select,
    /// Multiple selection.
    MultiSelect,
    /// Boolean confirmation.
    Confirm,
}

pub(crate) enum Event {
    Key(Key),
    // Native console reads still redraw on the next key; scripted transports can signal a pure resize.
    #[cfg_attr(not(feature = "testing"), allow(dead_code))]
    Resize,
}

#[derive(Debug)]
pub(crate) enum Operation<'a> {
    Write(&'a str),
    WriteLine(&'a str),
    Newline,
    Up(usize),
    Home,
    Right(usize),
    Clear,
    ClearLastLines(usize),
    Hide,
    Show,
    Flush,
    Reset,
}

// Transport only: rendering, validation, state transitions and ownership remain in the widget runners.
pub(crate) trait Backend {
    fn attended(&self) -> bool;
    fn size(&self) -> (u16, u16);
    fn read_event(&self) -> Result<Event>;
    fn execute(&self, operation: Operation<'_>) -> Result<()>;
    fn begin_prompt(&self, _kind: PromptKind) {}
    fn end_prompt(&self) {}
    fn observe_frame(&self, _size: (u16, u16), _rows: &[String], _cursor: Option<(usize, usize)>) {}
}

pub(crate) struct PromptScope<'a>(&'a dyn Backend);

impl<'a> PromptScope<'a> {
    pub fn new(backend: &'a dyn Backend, kind: PromptKind) -> Self {
        backend.begin_prompt(kind);
        Self(backend)
    }
}

impl Drop for PromptScope<'_> {
    fn drop(&mut self) {
        self.0.end_prompt();
    }
}

impl Backend for Term {
    fn attended(&self) -> bool {
        self.is_term()
    }
    fn size(&self) -> (u16, u16) {
        Term::size(self)
    }
    fn read_event(&self) -> Result<Event> {
        Ok(Event::Key(self.read_key_raw()?))
    }

    fn execute(&self, operation: Operation<'_>) -> Result<()> {
        let mut writer = self;
        match operation {
            Operation::Write(text) => writer.write_all(text.as_bytes())?,
            Operation::WriteLine(text) => self.write_line(text)?,
            Operation::Newline => {
                // Establish column zero even when the caller disabled OPOST/newline translation.
                writer.write_all(b"\r\n")?;
                self.flush()?;
            }
            Operation::Up(rows) => {
                if rows > 0 {
                    self.move_cursor_up(rows)?;
                }
            }
            Operation::Home => self.move_cursor_left(usize::from(Term::size(self).1).max(1))?,
            Operation::Right(columns) => {
                if columns > 0 {
                    self.move_cursor_right(columns)?;
                }
            }
            Operation::Clear => self.clear_to_end_of_screen()?,
            Operation::ClearLastLines(rows) => self.clear_last_lines(rows)?,
            Operation::Hide => self.hide_cursor()?,
            Operation::Show => self.show_cursor()?,
            Operation::Flush => self.flush()?,
            Operation::Reset => {
                writer.write_all(b"\x1b[0m")?;
                self.flush()?;
            }
        }
        Ok(())
    }
}

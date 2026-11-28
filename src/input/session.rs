use super::view::InputFrame;
use crate::Result;
use console::Term;
use std::io::Write;

// A private input-session test seam, limited to operations needed for this editor's cursor.
#[derive(Debug)]
pub(super) enum Operation<'a> {
    Write(&'a str),
    Newline,
    Up(usize),
    Home,
    Right(usize),
    Clear,
    Hide,
    Show,
    Flush,
    Reset,
}

pub(super) fn terminal(term: &Term, operation: Operation<'_>) -> Result<()> {
    let mut writer = term;
    match operation {
        Operation::Write(text) => {
            writer.write_all(text.as_bytes())?;
        }
        Operation::Newline => {
            // Establish column zero even if the caller entered with OPOST/newline translation disabled.
            writer.write_all(b"\r\n")?;
            term.flush()?;
        }
        Operation::Up(rows) => {
            if rows > 0 {
                term.move_cursor_up(rows)?;
            }
        }
        Operation::Home => term.move_cursor_left(usize::from(term.size().1).max(1))?,
        Operation::Right(columns) => {
            if columns > 0 {
                term.move_cursor_right(columns)?;
            }
        }
        Operation::Clear => term.clear_to_end_of_screen()?,
        Operation::Hide => term.hide_cursor()?,
        Operation::Show => term.show_cursor()?,
        Operation::Flush => term.flush()?,
        Operation::Reset => {
            writer.write_all(b"\x1b[0m")?;
            term.flush()?;
        }
    }
    Ok(())
}

pub(super) struct Session<F: FnMut(Operation<'_>) -> Result<()>> {
    io: F,
    row: Option<usize>,
}

impl<F: FnMut(Operation<'_>) -> Result<()>> Session<F> {
    pub fn new(io: F) -> Self {
        Self { io, row: None }
    }

    fn clear(&mut self) -> Result<()> {
        if let Some(row) = self.row {
            (self.io)(Operation::Flush)?;
            (self.io)(Operation::Up(row))?;
            self.row = Some(0);
            (self.io)(Operation::Home)?;
            // The cursor can precede validation/footer rows; clear the owned trailing region too.
            (self.io)(Operation::Clear)?;
            self.row = None;
        }
        Ok(())
    }

    fn write_rows(&mut self, rows: &[String]) -> Result<()> {
        self.row = Some(0);
        for (index, text) in rows.iter().enumerate() {
            if index > 0 {
                (self.io)(Operation::Newline)?;
                self.row = Some(index);
            }
            // Bounded rows contain no newline or autowrap: failed content writes retain a known row.
            (self.io)(Operation::Write(text))?;
            (self.io)(Operation::Flush)?;
        }
        Ok(())
    }

    pub fn draw(&mut self, frame: &InputFrame) -> Result<()> {
        (self.io)(Operation::Hide)?;
        self.clear()?;
        (self.io)(Operation::Home)?;
        (self.io)(Operation::Clear)?;
        self.write_rows(&frame.rows)?;
        let current = self.row.unwrap_or(0);
        (self.io)(Operation::Up(current.saturating_sub(frame.cursor_row)))?;
        self.row = Some(frame.cursor_row);
        (self.io)(Operation::Home)?;
        (self.io)(Operation::Right(frame.cursor_column))?;
        (self.io)(Operation::Show)?;
        (self.io)(Operation::Flush)
    }

    pub fn finish(&mut self, summary: Option<&[String]>) -> Result<()> {
        self.clear()?;
        if let Some(rows) = summary {
            self.write_rows(rows)?;
            (self.io)(Operation::Newline)?;
            self.row = None;
        }
        (self.io)(Operation::Show)?;
        (self.io)(Operation::Flush)
    }
}

impl<F: FnMut(Operation<'_>) -> Result<()>> Drop for Session<F> {
    fn drop(&mut self) {
        let _ = (self.io)(Operation::Reset);
        let _ = self.clear();
        let _ = (self.io)(Operation::Show);
        let _ = (self.io)(Operation::Flush);
    }
}

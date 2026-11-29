use super::view::InputFrame;
use crate::Result;
pub(super) use crate::backend::Operation;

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

use crate::keyboard::InputAction;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug)]
pub(super) struct Editor {
    pub buffer: String,
    pub cursor: usize,
    pub view_start: usize,
    view_width: usize,
    pub feedback: Option<String>,
}

impl Editor {
    pub fn new(buffer: String) -> Self {
        Self {
            cursor: buffer.len(),
            buffer,
            view_start: 0,
            view_width: 0,
            feedback: None,
        }
    }

    pub fn previous(&self, position: usize) -> usize {
        self.buffer
            .grapheme_indices(true)
            .map(|(index, _)| index)
            .take_while(|&index| index < position)
            .last()
            .unwrap_or(0)
    }

    pub fn next(&self, position: usize) -> usize {
        self.buffer
            .grapheme_indices(true)
            .map(|(index, _)| index)
            .find(|&index| index > position)
            .unwrap_or(self.buffer.len())
    }

    fn repair(&mut self, preferred: usize) {
        // Insertions/deletions can merge neighboring clusters, making a formerly valid cursor interior.
        self.cursor = self
            .buffer
            .grapheme_indices(true)
            .map(|(index, _)| index)
            .chain(std::iter::once(self.buffer.len()))
            .find(|&index| index >= preferred)
            .unwrap_or(self.buffer.len());
        self.view_start = self
            .buffer
            .grapheme_indices(true)
            .map(|(index, _)| index)
            .take_while(|&index| index <= self.view_start.min(self.cursor))
            .last()
            .unwrap_or(0);
    }

    pub fn apply(&mut self, action: InputAction) {
        match action {
            InputAction::Insert(c) => {
                self.buffer.insert(self.cursor, c);
                self.repair(self.cursor + c.len_utf8());
                self.feedback = None;
            }
            InputAction::Left => self.cursor = self.previous(self.cursor),
            InputAction::Right => self.cursor = self.next(self.cursor),
            InputAction::Home => self.cursor = 0,
            InputAction::End => self.cursor = self.buffer.len(),
            InputAction::Backspace if self.cursor > 0 => {
                let start = self.previous(self.cursor);
                self.buffer.drain(start..self.cursor);
                self.repair(start);
                self.feedback = None;
            }
            InputAction::Delete if self.cursor < self.buffer.len() => {
                let end = self.next(self.cursor);
                self.buffer.drain(self.cursor..end);
                self.repair(self.cursor);
                self.feedback = None;
            }
            _ => {}
        }
    }

    pub fn viewport(&mut self, width: usize) -> (&str, usize) {
        self.repair(self.cursor);
        self.view_start = self.view_start.min(self.cursor);
        if width > self.view_width
            || console::measure_text_width(&self.buffer[self.view_start..self.cursor]) > width
        {
            // Walk the cursor's suffix once, not successively remeasure a long buffer (quadratic).
            let mut columns = 0;
            self.view_start = self.cursor;
            for (index, grapheme) in self.buffer[..self.cursor].grapheme_indices(true).rev() {
                let size = console::measure_text_width(grapheme);
                if columns + size > width {
                    break;
                }
                columns += size;
                self.view_start = index;
            }
        }
        self.view_width = width;
        let mut end = self.view_start;
        let mut columns = 0;
        for grapheme in self.buffer[self.view_start..].graphemes(true) {
            let size = console::measure_text_width(grapheme);
            if columns + size > width {
                break;
            }
            columns += size;
            end += grapheme.len();
        }
        let cursor = console::measure_text_width(&self.buffer[self.view_start..self.cursor]);
        (&self.buffer[self.view_start..end], cursor)
    }
}

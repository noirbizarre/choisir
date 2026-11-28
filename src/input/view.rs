use super::editor::Editor;
use crate::{
    ContextPosition, DefaultDisplay, HeadingOverflow, InputPosition, PromptLayout, Result,
    layout::{
        PromptMetadata,
        blocks::{self, Blocks},
        clean, isolated, plain_boundaries,
        text::{ellipsize, truncate, wrapped_lines},
    },
};
use dialoguer::theme::Theme;

#[derive(Debug)]
pub(super) struct InputFrame {
    pub rows: Vec<String>,
    pub cursor_row: usize,
    pub cursor_column: usize,
}

pub(super) struct View<'a> {
    pub prompt: &'a PromptMetadata,
    pub layout: &'a PromptLayout,
    pub theme: &'a dyn Theme,
    pub default_text: Option<&'a str>,
    pub show_default: bool,
}

impl View<'_> {
    pub fn summary(&self, text: &str, report: bool, cols: usize) -> Result<Option<Vec<String>>> {
        if !report {
            return Ok(None);
        }
        let mut summary = String::new();
        self.theme.format_input_prompt_selection(
            &mut summary,
            &clean(&self.prompt.question),
            &clean(text),
        )?;
        Ok(Some(wrapped_lines(&summary, cols.saturating_sub(1))))
    }

    fn prefix(
        &self,
        question: &str,
        below: bool,
        hint: Option<&str>,
        width: usize,
    ) -> Result<Vec<String>> {
        // Only the renderer introduces this newline; caller content was already sanitized.
        let question = if below && !question.is_empty() {
            format!("{question}\n")
        } else {
            question.into()
        };
        let mut prefix = String::new();
        self.theme
            .format_input_prompt(&mut prefix, &question, hint)?;
        let prefix = plain_boundaries(prefix);
        // Keep a trailing empty row from a custom formatter: it is a valid editable origin.
        Ok(
            if self.layout.heading_overflow == HeadingOverflow::Truncate {
                wrapped_lines(&prefix, usize::MAX)
                    .into_iter()
                    .map(|row| truncate(&row, width))
                    .collect()
            } else {
                wrapped_lines(&prefix, width)
            },
        )
    }

    pub fn frame(&self, editor: &mut Editor, rows: usize, cols: usize) -> Result<InputFrame> {
        let width = cols.saturating_sub(1);
        let budget = rows.saturating_sub(1).max(1);
        let wrap = blocks::wraps(self.prompt, self.layout, false);
        let mut blocks = Blocks::default();
        blocks.help(self.prompt, self.layout, width, wrap);
        blocks.keybindings(
            blocks::bindings(&[
                ("←→", "move"),
                ("Home/End", "jump"),
                ("Backspace/Delete", "edit"),
                ("Enter", "accept"),
                ("Esc", "cancel"),
            ]),
            self.layout,
            width,
            wrap,
        );
        let question = blocks.question(self.prompt, self.layout);
        let mut below = match self.layout.input_position {
            InputPosition::Auto => {
                self.prompt.help_text().is_some()
                    && self.layout.help_position != ContextPosition::Hidden
            }
            InputPosition::Inline => false,
            InputPosition::Below => true,
        };
        let mut hint =
            if self.show_default && self.layout.input_default_display == DefaultDisplay::Hint {
                self.default_text
            } else {
                None
            };
        let mut prefix = self.prefix(&question, below, hint, width)?;
        if !below
            && prefix
                .last()
                .is_some_and(|row| console::measure_text_width(row) + 2 > width)
        {
            below = true;
            prefix = self.prefix(&question, true, hint, width)?;
        }
        if hint.is_some()
            && prefix
                .last()
                .is_some_and(|row| console::measure_text_width(row) + 2 > width)
        {
            hint = None;
            prefix = self.prefix(&question, below, hint, width)?;
        }
        let last = prefix.pop().unwrap_or_default();
        // A custom marker may itself be wider than the terminal. Leave cursor/text cells first.
        let last = truncate(&last, width.saturating_sub(2));
        let origin = console::measure_text_width(&last);
        let capacity = width.saturating_sub(origin + 1);
        let ghost = editor.buffer.is_empty()
            && self.default_text.is_some()
            && self.show_default
            && self.layout.input_default_display == DefaultDisplay::Ghost;
        let (text, cursor) = if ghost {
            let text = ellipsize(self.default_text.unwrap_or(""), capacity);
            (
                isolated(&self.layout.input_ghost_style.apply_to(text).to_string()),
                0,
            )
        } else {
            let (text, cursor) = editor.viewport(capacity);
            (text.to_owned(), cursor)
        };
        let editable = plain_boundaries(format!("{last}{text}"));
        blocks.heading = prefix;
        if let Some(error) = &editor.feedback {
            let mut text = String::new();
            self.theme.format_error(&mut text, &clean(error))?;
            let text = console::Style::new()
                .for_stderr()
                .red()
                .apply_to(text)
                .to_string();
            blocks.validation = wrapped_lines(&text, width);
        }
        blocks.fit(budget, 1);
        let cursor_row = blocks.before_interaction(!below);
        Ok(InputFrame {
            rows: blocks.finish([editable], !below, width),
            cursor_row,
            cursor_column: (origin + cursor).min(cols.saturating_sub(1)),
        })
    }
}

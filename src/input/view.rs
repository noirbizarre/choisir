use super::{constraints::Presentation, editor::Editor};
use crate::{
    ContextPosition, CounterPosition, DefaultDisplay, HeadingOverflow, InputPosition, PromptLayout,
    Result,
    layout::{
        PromptMetadata,
        blocks::{self, Blocks},
        clean, isolated, plain_boundaries,
        text::{ellipsize, truncate, wrapped_lines},
    },
    theme::{
        DisplayRole,
        display::{self, DisplayText},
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
    pub display_text: DisplayText<'a>,
    pub prompt: &'a PromptMetadata,
    pub layout: &'a PromptLayout,
    pub theme: &'a dyn Theme,
    pub default_text: Option<&'a str>,
    pub show_default: bool,
    pub constraints: Presentation,
}

impl View<'_> {
    pub fn summary(&self, text: &str, report: bool, cols: usize) -> Result<Option<Vec<String>>> {
        if !report {
            return Ok(None);
        }
        let mut summary = String::new();
        self.theme.format_input_prompt_selection(
            &mut summary,
            &display::text(
                self.display_text,
                DisplayRole::Question,
                &self.prompt.question,
            ),
            &display::text(self.display_text, DisplayRole::AcceptedAnswer, text),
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
        // Feedback temporarily hides guidance, but must not move an Auto editor back inline.
        let guidance = !self.constraints.hint.is_empty()
            && self.layout.constraint_hints_position != ContextPosition::Hidden;
        let wrap = blocks::wraps(self.prompt, self.layout, guidance);
        let mut blocks = Blocks::default();
        blocks.help(self.prompt, self.layout, width, wrap);
        if guidance && editor.feedback.is_none() {
            blocks.place(
                self.layout
                    .help_style
                    .apply_to(&self.constraints.hint)
                    .to_string(),
                self.layout.constraint_hints_position,
                width,
                wrap,
            );
        }
        let counter = if self.constraints.counter == CounterPosition::None {
            None
        } else {
            let (text, valid) = self.constraints.count(&editor.buffer);
            let style = console::Style::new().for_stderr();
            let mut style = if valid { style.green() } else { style.red() };
            if self.constraints.counter == CounterPosition::Footer {
                style = style.dim();
            }
            Some(style.apply_to(text).to_string())
        };
        let mut keys = blocks::bindings(&[
            ("←→", "move"),
            ("Home/End", "jump"),
            ("Backspace/Delete", "edit"),
            ("Enter", "accept"),
            ("Esc", "cancel"),
        ]);
        if self.constraints.counter == CounterPosition::Footer
            && let Some(counter) = &counter
        {
            if self.layout.keybindings_position == ContextPosition::Footer {
                keys = format!("{counter} · {keys}");
            } else {
                blocks.place(counter.clone(), ContextPosition::Footer, width, wrap);
            }
        }
        blocks.keybindings(keys, self.layout, width, wrap);
        let mut question = blocks.question(self.prompt, self.layout, self.display_text);
        if self.constraints.counter == CounterPosition::Prompt
            && let Some(counter) = counter
        {
            if !question.is_empty() {
                question.push(' ');
            }
            question.push_str(&isolated(&counter));
        }
        let mut below = match self.layout.input_position {
            InputPosition::Auto => {
                (self.prompt.help_text().is_some()
                    && self.layout.help_position != ContextPosition::Hidden)
                    || guidance
            }
            InputPosition::Inline => false,
            InputPosition::Below => true,
        };
        // Keep preview replacements local: accepting a default and counters still use the original value.
        let preview = if self.show_default
            && (editor.buffer.is_empty()
                || self.layout.input_default_display == DefaultDisplay::Hint)
        {
            self.default_text
                .map(|text| display::text(self.display_text, DisplayRole::DefaultPreview, text))
        } else {
            None
        };
        let mut hint = if self.layout.input_default_display == DefaultDisplay::Hint {
            preview.as_deref()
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
            let text = ellipsize(preview.as_deref().unwrap_or(""), capacity);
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

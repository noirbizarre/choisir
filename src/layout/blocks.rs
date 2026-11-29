use super::{
    ContextPosition, HeadingOverflow, PromptLayout, PromptMetadata, clean, isolated,
    text::{lines, truncate, wrapped_lines},
};

#[derive(Default)]
pub(crate) struct Blocks {
    pub above: Vec<String>,
    pub heading: Vec<String>,
    pub below: Vec<String>,
    pub validation: Vec<String>,
    pub footer: Vec<String>,
    pub keys: Vec<String>,
    pub inline: Vec<String>,
}

impl Blocks {
    pub fn place(&mut self, text: String, position: ContextPosition, width: usize, wrap: bool) {
        let rows = || {
            if wrap {
                wrapped_lines(&text, width)
            } else {
                lines(&text, width)
            }
        };
        match position {
            ContextPosition::Hidden => {}
            ContextPosition::Inline => self.inline.push(text),
            ContextPosition::Above => self.above.extend(rows()),
            ContextPosition::Below => self.below.extend(rows()),
            ContextPosition::Footer => self.footer.extend(rows()),
        }
    }
    pub fn len(&self) -> usize {
        self.above.len()
            + self.heading.len()
            + self.below.len()
            + self.validation.len()
            + self.footer.len()
            + self.keys.len()
    }
    pub fn before_interaction(&self, inline: bool) -> usize {
        self.above.len() + self.heading.len() + if inline { 0 } else { self.below.len() }
    }
    pub fn fit(&mut self, budget: usize, interaction_rows: usize) {
        // Explanations and hints yield space before interaction, with validation retained longest.
        while self.len() + interaction_rows > budget {
            let removed = self
                .keys
                .pop()
                .or_else(|| self.footer.pop())
                .or_else(|| self.above.pop())
                .or_else(|| self.below.pop())
                .or_else(|| self.heading.pop())
                .or_else(|| self.validation.pop());
            if removed.is_none() {
                break;
            }
        }
    }
    pub fn finish(
        self,
        interaction: impl IntoIterator<Item = String>,
        inline: bool,
        width: usize,
    ) -> Vec<String> {
        let mut rows = self.above;
        rows.extend(self.heading);
        if inline {
            rows.extend(interaction);
            rows.extend(self.below);
        } else {
            rows.extend(self.below);
            rows.extend(interaction);
        }
        rows.extend(self.validation);
        rows.extend(self.footer);
        rows.extend(self.keys);
        rows.into_iter().map(|row| truncate(&row, width)).collect()
    }
    pub fn help(
        &mut self,
        prompt: &PromptMetadata,
        layout: &PromptLayout,
        width: usize,
        wrap: bool,
    ) {
        if let Some(text) = prompt.help_text() {
            self.place(
                layout.help_style.apply_to(text).to_string(),
                layout.help_position,
                width,
                wrap,
            );
        }
    }
    pub fn keybindings(&mut self, text: String, layout: &PromptLayout, width: usize, wrap: bool) {
        if layout.keybindings_position == ContextPosition::Footer {
            self.keys = if wrap {
                wrapped_lines(&text, width)
            } else {
                lines(&text, width)
            };
        } else {
            self.place(text, layout.keybindings_position, width, wrap);
        }
    }
    pub fn question(
        &self,
        prompt: &PromptMetadata,
        layout: &PromptLayout,
        display: crate::theme::display::DisplayText<'_>,
    ) -> String {
        let mut question = crate::theme::display::text(
            display,
            crate::theme::DisplayRole::Question,
            &prompt.question,
        );
        let separator = clean(&layout.help_separator);
        for part in &self.inline {
            if !question.is_empty() {
                question.push_str(&isolated(
                    &layout.help_style.apply_to(&separator).to_string(),
                ));
            }
            question.push_str(&isolated(part));
        }
        question
    }
}

pub(crate) fn wraps(prompt: &PromptMetadata, layout: &PromptLayout, inline_extra: bool) -> bool {
    match layout.heading_overflow {
        HeadingOverflow::Auto => {
            (prompt.help_text().is_some() && layout.help_position != ContextPosition::Hidden)
                || layout.keybindings_position == ContextPosition::Inline
                || inline_extra
        }
        HeadingOverflow::Wrap => true,
        HeadingOverflow::Truncate => false,
    }
}

pub(crate) fn bindings(bindings: &[(&str, &str)]) -> String {
    let keys = console::Style::new().for_stderr().cyan().dim();
    let descriptions = console::Style::new().for_stderr().white().dim();
    let separator = descriptions.apply_to(" · ").to_string();
    bindings
        .iter()
        .map(|(key, text)| format!("{} {}", keys.apply_to(key), descriptions.apply_to(text)))
        .collect::<Vec<_>>()
        .join(&separator)
}

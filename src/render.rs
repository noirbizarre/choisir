use crate::layout::text::{lines, truncate, wrapped_lines};
use crate::{
    ContextPosition, HeadingOverflow, PromptLayout, Result,
    layout::{PromptMetadata, description, isolated, plain_boundaries},
    search::Matches,
    state::{Item, State},
};
use dialoguer::theme::Theme;

pub(crate) struct RenderContext<'a> {
    pub prompt: &'a PromptMetadata,
    pub layout: &'a PromptLayout,
    pub theme: &'a dyn Theme,
    pub counter: CounterPosition,
}

/// Where MultiSelect displays its global selection count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CounterPosition {
    /// Hide the counter (default). Constraint errors are still displayed.
    #[default]
    None,
    /// Append the counter to the question on the same line.
    Prompt,
    /// Prefix the keyboard help with the counter on the same line.
    Footer,
}

fn highlight(label: &str, indices: &[usize], style: &console::Style) -> String {
    let mut output = String::new();
    let mut start = 0;
    let mut matched = false;
    for (index, character) in label.char_indices() {
        // Frizbee may identify UTF-8 continuation bytes: highlight their entire character.
        let next = indices
            .iter()
            .any(|&i| (index..index + character.len_utf8()).contains(&i));
        if next != matched {
            let part = &label[start..index];
            if matched {
                output.push_str(&style.apply_to(part).to_string());
            } else {
                output.push_str(part);
            }
            start = index;
            matched = next;
        }
    }
    if matched {
        output.push_str(&style.apply_to(&label[start..]).to_string());
    } else {
        output.push_str(&label[start..]);
    }
    output
}

pub(crate) use crate::layout::clean;

fn help(state: &State, compact: bool, inline: bool) -> String {
    let mut bindings = vec![(if inline { "←→" } else { "↑↓" }, "move")];
    if state.multiple {
        bindings.push(("Space", "toggle"));
        bindings.push(if compact {
            ("Ctrl+A", "invert")
        } else {
            ("Ctrl+A/Home", "invert all")
        });
    }
    let shortcuts = state
        .shortcuts
        .iter()
        .map(|(key, _)| key.to_ascii_uppercase().to_string())
        .collect::<Vec<_>>()
        .join("/");
    if !shortcuts.is_empty() {
        bindings.push((&shortcuts, "choose"));
    }
    bindings.push(("Enter", "confirm"));
    bindings.push(match &state.confirmation {
        Some(confirmation) if confirmation.allow_cancel => ("Esc/Q", "cancel"),
        Some(_) => ("Ctrl+C", "cancel"),
        None => ("Esc", "clear/cancel"),
    });
    // Target stderr like the default interaction so redirected stdout does not disable styling.
    let key_style = console::Style::new().for_stderr().cyan().dim();
    let description_style = console::Style::new().for_stderr().white().dim();
    let separator = description_style.apply_to(" · ").to_string();
    bindings
        .into_iter()
        .map(|(key, description)| {
            format!(
                "{} {}",
                key_style.apply_to(key),
                description_style.apply_to(description)
            )
        })
        .collect::<Vec<_>>()
        .join(&separator)
}

fn inline_choices(
    state: &State,
    width: usize,
    option: &mut impl FnMut(usize) -> Result<Vec<String>>,
) -> Result<Option<String>> {
    let mut buttons = String::new();
    for &index in &state.visible {
        let row = option(index)?;
        // Descriptions and custom multiline item themes retain the ordinary list layout.
        if row.len() != 1 {
            return Ok(None);
        }
        if !buttons.is_empty() {
            buttons.push(' ');
        }
        let style = console::Style::new().for_stderr();
        let style = if state.active == Some(index) {
            style.bold()
        } else {
            style
        };
        // Remove only choisir's outer indent, leaving the theme's opaque item formatting intact.
        buttons.push_str(&format!(
            "{}{}{}",
            style.apply_to("["),
            row[0].strip_prefix(' ').unwrap_or(&row[0]),
            style.apply_to("]")
        ));
        // Stop early rather than formatting an entire large list that needs the vertical viewport anyway.
        if console::measure_text_width(&buttons) > width {
            return Ok(None);
        }
    }
    if buttons.is_empty() {
        return Ok(None);
    }
    Ok(Some(buttons))
}

#[derive(Default)]
struct Blocks {
    above: Vec<String>,
    heading: Vec<String>,
    below: Vec<String>,
    validation: Vec<String>,
    footer: Vec<String>,
    keys: Vec<String>,
    inline: Vec<String>,
}

impl Blocks {
    fn place(&mut self, text: String, position: ContextPosition, width: usize, wrap: bool) {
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

    fn len(&self) -> usize {
        self.above.len()
            + self.heading.len()
            + self.below.len()
            + self.validation.len()
            + self.footer.len()
            + self.keys.len()
    }

    fn fit(&mut self, budget: usize, interaction_rows: usize) {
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

    fn finish(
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
}

fn constraint_hint<T>(items: &[Item<T>], state: &State) -> Option<String> {
    if !state.multiple || state.constraint_error().is_some() || state.feedback.is_some() {
        return None;
    }
    match (state.min, state.max) {
        (min, max) if min == max => Some(format!("Select exactly {min}")),
        (0, max) if max < items.len() => Some(format!("Select up to {max}")),
        (min, max) if min > 0 && max < items.len() => {
            Some(format!("Select between {min} and {max}"))
        }
        (min, _) if min > 0 => Some(format!("Select at least {min}")),
        _ => None,
    }
}

fn prepare<T>(
    items: &[Item<T>],
    state: &State,
    context: &RenderContext<'_>,
    width: usize,
    inline: bool,
) -> Result<Blocks> {
    let layout = context.layout;
    let help_text = context.prompt.help_text();
    let guidance = constraint_hint(items, state);
    let wrap = match layout.heading_overflow {
        HeadingOverflow::Auto => {
            (help_text.is_some() && layout.help_position != ContextPosition::Hidden)
                || layout.keybindings_position == ContextPosition::Inline
                || (guidance.is_some()
                    && layout.constraint_hints_position == ContextPosition::Inline)
        }
        HeadingOverflow::Wrap => true,
        HeadingOverflow::Truncate => false,
    };
    let mut blocks = Blocks::default();
    if let Some(text) = help_text {
        blocks.place(
            layout.help_style.apply_to(text).to_string(),
            layout.help_position,
            width,
            wrap,
        );
    }
    if let Some(text) = guidance {
        blocks.place(
            layout.help_style.apply_to(text).to_string(),
            layout.constraint_hints_position,
            width,
            wrap,
        );
    }
    let counter = if state.multiple && context.counter != CounterPosition::None {
        let style = console::Style::new().for_stderr();
        let style = if state.constraint_error().is_none() {
            style.green()
        } else {
            style.red()
        };
        let style = if context.counter == CounterPosition::Footer {
            style.dim()
        } else {
            style
        };
        Some(
            style
                .apply_to(format!("{}/{}", state.count(), state.max))
                .to_string(),
        )
    } else {
        None
    };
    let mut keys = help(state, false, inline);
    if let Some(counter) = &counter
        && context.counter == CounterPosition::Footer
    {
        if layout.keybindings_position == ContextPosition::Footer {
            if console::measure_text_width(&format!("{counter} · {keys}")) > width {
                keys = help(state, true, inline);
            }
            keys = format!("{counter} · {keys}");
        } else {
            blocks.place(counter.clone(), ContextPosition::Footer, width, wrap);
        }
    }
    if layout.keybindings_position == ContextPosition::Footer {
        blocks.keys = if wrap {
            wrapped_lines(&keys, width)
        } else {
            lines(&keys, width)
        };
    } else {
        blocks.place(keys, layout.keybindings_position, width, wrap);
    }
    let mut question = clean(&context.prompt.question);
    let separator = clean(&layout.help_separator);
    for part in &blocks.inline {
        if !question.is_empty() {
            question.push_str(&isolated(
                &layout.help_style.apply_to(&separator).to_string(),
            ));
        }
        question.push_str(&isolated(part));
    }
    let mut heading = String::new();
    if let Some(confirmation) = &state.confirmation {
        let active = if confirmation.show_default || confirmation.interacted {
            state.active.map(|i| i == 0)
        } else {
            None
        };
        context
            .theme
            .format_confirm_prompt(&mut heading, &question, active)?;
    } else if state.multiple {
        context
            .theme
            .format_multi_select_prompt(&mut heading, &question)?;
    } else {
        context
            .theme
            .format_select_prompt(&mut heading, &question)?;
    }
    heading = plain_boundaries(heading);
    if let Some(counter) = counter
        && context.counter == CounterPosition::Prompt
    {
        heading.push_str(&format!(" {counter}"));
    }
    blocks.heading = if wrap || state.confirmation.is_some() {
        wrapped_lines(&heading, width)
    } else {
        lines(&heading, width)
    };
    if state.multiple
        && let Some(message) = state
            .constraint_error()
            .as_ref()
            .or(state.feedback.as_ref())
    {
        let mut error = String::new();
        context.theme.format_error(&mut error, message)?;
        let error = console::Style::new()
            .for_stderr()
            .red()
            .apply_to(error.lines().collect::<Vec<_>>().join(" "))
            .to_string();
        blocks.validation = if wrap {
            wrapped_lines(&error, width)
        } else {
            lines(&error, width)
        };
    }
    Ok(blocks)
}

#[cfg(test)]
pub(crate) fn frame<T>(
    items: &[Item<T>],
    state: &State,
    prompt: &str,
    theme: &dyn Theme,
    rows: usize,
    cols: usize,
    counter_position: CounterPosition,
) -> Result<Vec<String>> {
    let metadata = PromptMetadata {
        question: prompt.into(),
        help: None,
    };
    let layout = PromptLayout::default();
    frame_configured(
        items,
        state,
        &RenderContext {
            prompt: &metadata,
            layout: &layout,
            theme,
            counter: counter_position,
        },
        rows,
        cols,
    )
}

pub(crate) fn frame_configured<T>(
    items: &[Item<T>],
    state: &State,
    context: &RenderContext<'_>,
    rows: usize,
    cols: usize,
) -> Result<Vec<String>> {
    // One spare column avoids the terminal's delayed right-margin wrapping.
    let width = cols.saturating_sub(1);
    let budget = rows.saturating_sub(1).max(1);
    if state.confirmation.is_some() {
        let mut blocks = prepare(items, state, context, width, true)?;
        let mut interaction = std::mem::take(&mut blocks.heading);
        while interaction.len() > 1
            && interaction
                .last()
                .is_some_and(|line| console::strip_ansi_codes(line).trim().is_empty())
        {
            interaction.pop();
        }
        blocks.fit(budget, interaction.len().min(budget));
        let available = budget.saturating_sub(blocks.len()).max(1);
        // Retain the button end of the opaque confirmation hook on short terminals.
        let excess = interaction.len().saturating_sub(available);
        interaction.drain(..excess);
        return Ok(blocks.finish(interaction, true, width));
    }
    let mut matches = Matches::new(state.search, &state.query);
    let match_style = console::Style::new().for_stderr().yellow();
    let mut option = |i: usize| -> Result<Vec<String>> {
        let mut text = String::new();
        let label = clean(&items[i].label);
        let label = highlight(&label, &matches.indices(&label), &match_style);
        if state.multiple {
            context.theme.format_multi_select_prompt_item(
                &mut text,
                &label,
                state.selected[i],
                state.active == Some(i),
            )?;
        } else {
            context
                .theme
                .format_select_prompt_item(&mut text, &label, state.active == Some(i))?;
        }
        let mut row: Vec<_> = lines(&text, usize::MAX)
            .into_iter()
            .map(|line| format!(" {line}"))
            .collect();
        if row.is_empty() {
            row.push(" ".into());
        }
        Ok(description::compose(
            row,
            items[i].description.as_deref(),
            context.layout,
            width,
        ))
    };
    // A description beside its label still belongs to a vertical option, not a horizontal button.
    let described = state.inline
        && state
            .visible
            .iter()
            .any(|&i| description::normalized(items[i].description.as_deref()).is_some());
    let buttons = if state.inline && !described {
        inline_choices(state, width, &mut option)?
    } else {
        None
    };
    let mut blocks = prepare(items, state, context, width, buttons.is_some())?;
    if let Some(mut buttons) = buttons {
        // Below-heading help is a separate block, never the target of inline choice insertion.
        if let Some(question) = blocks.heading.pop_if(|question| {
            console::measure_text_width(question) + 1 + console::measure_text_width(&buttons)
                <= width
        }) {
            buttons = format!("{question} {buttons}");
        }
        blocks.fit(budget, 1);
        return Ok(blocks.finish([buttons], true, width));
    }
    blocks.fit(budget, 1);
    let available = budget.saturating_sub(blocks.len()).max(1);
    let active = state
        .active
        .and_then(|i| state.visible.iter().position(|v| *v == i))
        .unwrap_or(0);
    // Only format the visible window: a large option list must not render every item per keystroke.
    let mut body = std::collections::VecDeque::new();
    if let Some(&index) = state.visible.get(active) {
        body.extend(option(index)?.into_iter().take(available));
        for &index in state.visible[..active].iter().rev() {
            let row = option(index)?;
            if body.len() + row.len() > available {
                break;
            }
            for line in row.into_iter().rev() {
                body.push_front(line);
            }
        }
        for &index in &state.visible[active + 1..] {
            if body.len() >= available {
                break;
            }
            body.extend(option(index)?.into_iter().take(available - body.len()));
        }
    } else {
        body.push_back(" No matching options".into());
    }
    Ok(blocks.finish(body, false, width))
}

pub(crate) fn summary<T>(
    items: &[Item<T>],
    state: &State,
    prompt: &str,
    theme: &dyn Theme,
) -> Result<String> {
    let mut text = String::new();
    if state.confirmation.is_some() {
        theme.format_confirm_prompt_selection(
            &mut text,
            &clean(prompt),
            state.active.map(|index| index == 0),
        )?;
        return Ok(text);
    }
    if state.multiple {
        let labels: Vec<_> = items
            .iter()
            .zip(&state.selected)
            .filter(|(_, s)| **s)
            .map(|(i, _)| clean(&i.label))
            .collect();
        let refs: Vec<_> = labels.iter().map(String::as_str).collect();
        theme.format_multi_select_prompt_selection(&mut text, &clean(prompt), &refs)?;
    } else if let Some(i) = state.active {
        theme.format_select_prompt_selection(&mut text, &clean(prompt), &clean(&items[i].label))?;
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{highlight, truncate, wrapped_lines};

    #[test]
    fn yellow_highlighting_preserves_unicode_and_groups_adjacent_matched_characters() {
        let style = console::Style::new().yellow().force_styling(true);
        let text = highlight("aéBCz", &[2, 3, 4], &style);
        assert_eq!(text, format!("a{}z", style.apply_to("éBC")));
        assert_eq!(console::strip_ansi_codes(&text), "aéBCz");
        assert_eq!(highlight("plain", &[], &style), "plain");
    }

    #[test]
    fn wrapped_button_backgrounds_are_restored_and_reset_on_every_physical_row() {
        let style = console::Style::new()
            .white()
            .on_color256(24)
            .force_styling(true);
        let text = style.apply_to("Yes No Yes No").to_string();
        let rows = wrapped_lines(&text, 5);
        assert!(
            rows.iter()
                .all(|line| console::measure_text_width(line) <= 5)
        );
        assert!(rows.iter().all(|line| line.ends_with("\x1b[0m")));
        assert!(rows.iter().all(|line| line.contains("\x1b[48;5;24m")));
        assert_eq!(
            rows.iter()
                .map(|line| console::strip_ansi_codes(line).into_owned())
                .collect::<String>(),
            "Yes No Yes No"
        );
    }

    #[test]
    fn unicode_wrapping_and_truncation_do_not_split_combining_or_emoji_clusters() {
        assert_eq!(wrapped_lines("Ae\u{301}B", 1), ["A", "e\u{301}", "B"]);
        assert_eq!(wrapped_lines("A❤️B", 2), ["A", "❤️", "B"]);
        assert_eq!(wrapped_lines("A👩‍👩‍👧‍👦B", 2), ["A", "👩‍👩‍👧‍👦", "B"]);
        assert_eq!(wrapped_lines("界面", 2), ["界", "面"]);
        assert_eq!(truncate("e\u{301}B", 1), "e\u{301}");
        assert_eq!(truncate("A❤️B", 2), "A");
        assert_eq!(wrapped_lines("❤️", 1), [""]);
    }

    #[test]
    fn style_changes_do_not_split_words_or_emoji_during_layout() {
        let red = console::Style::new().red().force_styling(true);
        let blue = console::Style::new().blue().force_styling(true);
        let text = format!("A{}{}B", red.apply_to("❤"), blue.apply_to("\u{fe0f}"));
        let rows: Vec<_> = wrapped_lines(&text, 2)
            .iter()
            .map(|row| console::strip_ansi_codes(row).into_owned())
            .collect();
        assert_eq!(rows, ["A", "❤️", "B"]);
        assert_eq!(console::strip_ansi_codes(&truncate(&text, 2)), "A");
        let word = format!("A {}es", red.apply_to("Y"));
        let rows: Vec<_> = wrapped_lines(&word, 3)
            .iter()
            .map(|row| console::strip_ansi_codes(row).into_owned())
            .collect();
        assert_eq!(rows, ["A ", "Yes"]);
    }
}

use crate::{
    Result,
    search::Matches,
    state::{Item, State},
};
use dialoguer::theme::Theme;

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

// Prevent user-provided control sequences and newlines from escaping the frame.
pub(crate) fn clean(text: &str) -> String {
    console::strip_ansi_codes(text)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn lines(text: &str, width: usize) -> Vec<String> {
    text.lines()
        .map(|s| console::truncate_str(s, width, "").into_owned())
        .collect()
}

fn help(multiple: bool, compact: bool) -> String {
    let mut bindings = vec![("↑↓", "move")];
    if multiple {
        bindings.push(("Space", "toggle"));
        bindings.push(if compact {
            ("Ctrl+A", "invert")
        } else {
            ("Ctrl+A/Home", "invert all")
        });
    }
    bindings.extend([("Enter", "confirm"), ("Esc", "clear/cancel")]);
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

pub(crate) fn frame<T>(
    items: &[Item<T>],
    state: &State,
    prompt: &str,
    theme: &dyn Theme,
    rows: usize,
    cols: usize,
    counter_position: CounterPosition,
) -> Result<Vec<String>> {
    // One spare column avoids the terminal's delayed right-margin wrapping.
    let width = cols.saturating_sub(1);
    let mut head = String::new();
    if state.multiple {
        theme.format_multi_select_prompt(&mut head, &clean(prompt))?;
    } else {
        theme.format_select_prompt(&mut head, &clean(prompt))?;
    }
    let mut header = lines(&head, width);
    let mut footer = help(state.multiple, false);
    let mut feedback = None;
    if state.multiple {
        let constraint_error = state.constraint_error();
        let style = console::Style::new().for_stderr();
        let style = if constraint_error.is_none() {
            style.green()
        } else {
            style.red()
        };
        let style = if counter_position == CounterPosition::Footer {
            style.dim()
        } else {
            style
        };
        let counter = style
            .apply_to(format!("{}/{}", state.count(), state.max))
            .to_string();
        match counter_position {
            CounterPosition::None => {}
            CounterPosition::Prompt => {
                if let Some(question) = header.last_mut() {
                    question.push_str(&format!(" {counter}"));
                } else {
                    header.push(counter);
                }
            }
            CounterPosition::Footer => {
                if console::measure_text_width(&format!("{counter} · {footer}")) > width {
                    footer = help(state.multiple, true);
                }
                footer = format!("{counter} · {footer}");
            }
        }
        if let Some(message) = constraint_error.as_ref().or(state.feedback.as_ref()) {
            let mut error = String::new();
            theme.format_error(&mut error, message)?;
            // Custom themes may emit multiple lines; the constraint status remains one row.
            let error = error.lines().collect::<Vec<_>>().join(" ");
            feedback = Some(
                console::Style::new()
                    .for_stderr()
                    .red()
                    .apply_to(error)
                    .to_string(),
            );
        }
    }
    // Keep validation below the choices and before keyboard help; omit help first on short terminals.
    let mut footer: Vec<_> = feedback
        .into_iter()
        .chain(std::iter::once(footer))
        .collect();
    // Even tiny terminals get one option row; omit contextual rows first.
    let budget = rows.saturating_sub(1).max(1);
    while header.len() + footer.len() >= budget && !footer.is_empty() {
        footer.pop();
    }
    while header.len() >= budget {
        header.pop();
    }
    let available = budget.saturating_sub(header.len() + footer.len()).max(1);
    let mut matches = Matches::new(state.search, &state.query);
    let match_style = console::Style::new().for_stderr().yellow();
    let mut option = |i: usize| -> Result<Vec<String>> {
        let mut text = String::new();
        let label = clean(&items[i].label);
        let label = highlight(&label, &matches.indices(&label), &match_style);
        if state.multiple {
            theme.format_multi_select_prompt_item(
                &mut text,
                &label,
                state.selected[i],
                state.active == Some(i),
            )?;
        } else {
            theme.format_select_prompt_item(&mut text, &label, state.active == Some(i))?;
        }
        let mut row: Vec<_> = text.lines().map(|line| format!(" {line}")).collect();
        if row.is_empty() {
            row.push(" ".into());
        }
        if let Some(description) = &items[i].description {
            row.push(format!("     {}", clean(description)));
        }
        Ok(row)
    };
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
    header.extend(body);
    header.extend(footer);
    Ok(header
        .into_iter()
        .map(|s| console::truncate_str(&s, width, "").into_owned())
        .collect())
}

pub(crate) fn summary<T>(
    items: &[Item<T>],
    state: &State,
    prompt: &str,
    theme: &dyn Theme,
) -> Result<String> {
    let mut text = String::new();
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
    use super::highlight;

    #[test]
    fn yellow_highlighting_preserves_unicode_and_groups_adjacent_matched_characters() {
        let style = console::Style::new().yellow().force_styling(true);
        let text = highlight("aéBCz", &[2, 3, 4], &style);
        assert_eq!(text, format!("a{}z", style.apply_to("éBC")));
        assert_eq!(console::strip_ansi_codes(&text), "aéBCz");
        assert_eq!(highlight("plain", &[], &style), "plain");
    }
}

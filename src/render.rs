use crate::{
    Result, SearchMode,
    state::{Item, State},
};
use dialoguer::theme::Theme;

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

fn help(multiple: bool) -> String {
    let mut bindings = vec![("↑↓", "move")];
    if multiple {
        bindings.extend([("Space", "toggle"), ("Ctrl+A/Home", "invert all")]);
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
    if state.search != SearchMode::Disabled {
        header.push(format!(
            "Search: {} ({}/{})",
            state.query,
            state.visible.len(),
            items.len()
        ));
    }
    if state.multiple {
        // Keep the reason beside the count, including before the first keypress.
        let constraint_error = state.constraint_error();
        let style = console::Style::new().for_stderr();
        let style = if constraint_error.is_none() {
            style.green()
        } else {
            style.red()
        };
        let mut status = style
            .apply_to(format!("{}/{} selected", state.count(), state.max))
            .to_string();
        if let Some(message) = constraint_error.as_ref().or(state.feedback.as_ref()) {
            let mut error = String::new();
            theme.format_error(&mut error, message)?;
            // Custom themes may emit multiple lines; the constraint status remains one row.
            let error = error.lines().collect::<Vec<_>>().join(" ");
            status.push_str(" · ");
            status.push_str(
                &console::Style::new()
                    .for_stderr()
                    .red()
                    .apply_to(error)
                    .to_string(),
            );
        }
        header.push(status);
    }
    let mut footer = vec![help(state.multiple)];
    // Even tiny terminals get one option row; omit contextual rows first.
    let budget = rows.saturating_sub(1).max(1);
    while header.len() + footer.len() >= budget && !footer.is_empty() {
        footer.pop();
    }
    while header.len() >= budget {
        header.pop();
    }
    let available = budget.saturating_sub(header.len() + footer.len()).max(1);
    let option = |i: usize| -> Result<Vec<String>> {
        let mut text = String::new();
        if state.multiple {
            theme.format_multi_select_prompt_item(
                &mut text,
                &clean(&items[i].label),
                state.selected[i],
                state.active == Some(i),
            )?;
        } else {
            theme.format_select_prompt_item(
                &mut text,
                &clean(&items[i].label),
                state.active == Some(i),
            )?;
        }
        let mut row = lines(&text, width);
        if row.is_empty() {
            row.push(String::new());
        }
        if let Some(description) = &items[i].description {
            row.push(format!("    {}", clean(description)));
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
        body.push_back("No matching options".into());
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

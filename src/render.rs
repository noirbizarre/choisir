use crate::layout::text::{confirmation_lines, lines, truncate, wrapped_lines};
use crate::{
    ConfirmPosition, ContextPosition, HeadingOverflow, PromptLayout, Result,
    layout::{
        CONFIRM_BOUNDARY, PromptMetadata,
        blocks::{self, Blocks},
        description, plain_boundaries,
    },
    search::{Matches, highlight},
    state::{Item, NavigationGeometry, State},
    theme::{
        DisplayRole,
        display::{self, DisplayText},
    },
};
use dialoguer::theme::Theme;

pub(crate) struct RenderContext<'a> {
    pub display_text: DisplayText<'a>,
    pub report: bool,
    pub prompt: &'a PromptMetadata,
    pub layout: &'a PromptLayout,
    pub theme: &'a dyn Theme,
    pub counter: CounterPosition,
}

pub(crate) struct SelectionFrame {
    pub rows: Vec<String>,
    pub navigation: NavigationGeometry,
}

fn render_spans(
    spans: Vec<crate::RowSpan>,
    matches: &mut Matches,
    highlight_labels: bool,
    match_style: &console::Style,
) -> String {
    let spans: Vec<_> = spans
        .into_iter()
        .map(|mut span| {
            span.text = crate::layout::clean(&span.text);
            span
        })
        .collect();
    // Styling may split a label mid-match; match its logical text before projecting
    // offsets onto individual spans. Context never contributes bytes to that label.
    let label: String = spans
        .iter()
        .filter(|span| span.highlight)
        .map(|span| span.text.as_str())
        .collect();
    let indices = if highlight_labels {
        matches.indices(&label)
    } else {
        Vec::new()
    };
    let mut offset = 0;
    let mut text = String::new();
    for span in spans {
        let local = if span.highlight {
            let end = offset + span.text.len();
            let local = indices
                .iter()
                .copied()
                .filter(|index| (offset..end).contains(index))
                .map(|index| index - offset)
                .collect();
            offset = end;
            local
        } else {
            Vec::new()
        };
        let highlighted = highlight(&span.text, &local, match_style);
        text.push_str(&crate::layout::styled_text(&span.style, &highlighted));
    }
    text
}

/// Where MultiSelect displays its selection count or String Input displays its grapheme count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CounterPosition {
    /// Hide the counter (default). Constraint errors are still displayed.
    #[default]
    None,
    /// Append the counter to the question on the same line.
    Prompt,
    /// Prefix footer keyboard help, or display independently in the footer when hints are moved/hidden.
    Footer,
}

fn help(state: &State, compact: bool, inline: bool) -> String {
    let mut bindings = vec![(if inline { "←→" } else { "↑↓" }, "move")];
    if state.vim_enabled() {
        bindings.push(("j/k", "move"));
    }
    if state.page_navigation && !inline {
        bindings.push(("PgUp/PgDn", "page"));
    }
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
    blocks::bindings(&bindings)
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

fn constraint_hint<T>(items: &[Item<T>], state: &State) -> Option<String> {
    if !state.multiple || state.constraint_error().is_some() || state.feedback.is_some() {
        return None;
    }
    let leaves = items.len() - state.groups.len();
    match (state.min, state.max) {
        (min, max) if min == max => Some(format!("Select exactly {min}")),
        (0, max) if max < leaves => Some(format!("Select up to {max}")),
        (min, max) if min > 0 && max < leaves => Some(format!("Select between {min} and {max}")),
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
) -> Result<(Blocks, Vec<String>)> {
    let layout = context.layout;
    let guidance = constraint_hint(items, state);
    let wrap = blocks::wraps(
        context.prompt,
        layout,
        guidance.is_some() && layout.constraint_hints_position == ContextPosition::Inline,
    );
    let mut blocks = Blocks::default();
    blocks.help(context.prompt, layout, width, wrap);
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
    // Extra opt-in navigation bindings must stay discoverable rather than truncate the last binding.
    blocks.keybindings(
        keys,
        layout,
        width,
        wrap || state.vim_enabled() || (state.page_navigation && !inline),
    );
    let question = blocks.question(context.prompt, layout, context.display_text);
    let below = state.confirmation.is_some() && layout.confirm_position == ConfirmPosition::Below;
    let mut heading = String::new();
    if let Some(confirmation) = &state.confirmation {
        let active = if confirmation.show_default || confirmation.interacted {
            state.active.map(|i| i == 0)
        } else {
            None
        };
        context.theme.format_confirm_prompt(
            &mut heading,
            &if below {
                format!("{question}\n{CONFIRM_BOUNDARY}")
            } else {
                question.clone()
            },
            active,
        )?;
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
    if below {
        // Split logical rows from one theme call, retaining styles before laying out each block.
        let (heading, controls) = confirmation_lines(&heading, usize::MAX)?;
        let mut heading: Vec<_> = heading
            .into_iter()
            .flat_map(|row| {
                if layout.heading_overflow == HeadingOverflow::Truncate {
                    vec![truncate(&row, width)]
                } else {
                    wrapped_lines(&row, width)
                }
            })
            .collect();
        let controls = controls
            .into_iter()
            .flat_map(|row| wrapped_lines(&row, width))
            .collect();
        // An empty question should not consume the row that could keep a control visible.
        if heading
            .iter()
            .all(|row| console::strip_ansi_codes(row).trim().is_empty())
        {
            heading.clear();
        }
        blocks.heading = heading;
        return Ok((blocks, controls));
    }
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
    Ok((blocks, Vec::new()))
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
            display_text: None,
            report: true,
            prompt: &metadata,
            layout: &layout,
            theme,
            counter: counter_position,
        },
        rows,
        cols,
    )
}

#[cfg(test)]
pub(crate) fn frame_configured<T>(
    items: &[Item<T>],
    state: &State,
    context: &RenderContext<'_>,
    rows: usize,
    cols: usize,
) -> Result<Vec<String>> {
    Ok(frame_with_navigation(items, state, context, rows, cols)?.rows)
}

// Measure only a neighboring page, plus the first nonfitting item; never scan a whole long list.
fn page_target(
    indices: impl Iterator<Item = usize>,
    budget: usize,
    option: &mut impl FnMut(usize) -> Result<Vec<String>>,
) -> Result<Option<usize>> {
    let mut target = None;
    let mut used = 0usize;
    for index in indices {
        let height = option(index)?.len();
        if target.is_some() && height > budget.saturating_sub(used) {
            break;
        }
        target = Some(index);
        used = used.saturating_add(height);
        if used >= budget {
            break;
        }
    }
    Ok(target)
}

pub(crate) fn frame_with_navigation<T>(
    items: &[Item<T>],
    state: &State,
    context: &RenderContext<'_>,
    rows: usize,
    cols: usize,
) -> Result<SelectionFrame> {
    // One spare column avoids the terminal's delayed right-margin wrapping.
    let width = cols.saturating_sub(1);
    let budget = rows.saturating_sub(1).max(1);
    if state.confirmation.is_some() {
        let (mut blocks, mut interaction) = prepare(items, state, context, width, true)?;
        let inline = context.layout.confirm_position == ConfirmPosition::Inline;
        if inline {
            interaction = std::mem::take(&mut blocks.heading);
        }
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
        return Ok(SelectionFrame {
            rows: blocks.finish(interaction, inline, width),
            navigation: NavigationGeometry {
                effective_inline: true,
                ..Default::default()
            },
        });
    }
    let mut matches = Matches::new(state.search, &state.query);
    let match_style = console::Style::new().for_stderr().yellow();
    let mut option = |i: usize| -> Result<Vec<String>> {
        let mut text = String::new();
        let label = display::text(
            context.display_text,
            DisplayRole::OptionLabel,
            &items[i].label,
        );
        let indices = if state.search_fields.label() {
            matches.indices(&label)
        } else {
            Vec::new()
        };
        let selection = state.selection(i);
        if state.multiple
            && let Some(render) = &state.row_renderer
        {
            let spans = render(crate::MultiSelectRow {
                index: i,
                label: &label,
                selection,
                active: state.active == Some(i),
                section: state.is_section(i),
            });
            text = render_spans(
                spans,
                &mut matches,
                state.search_fields.label(),
                &match_style,
            );
        } else if state.multiple && selection == crate::SelectionState::Mixed {
            // Dialoguer's bool-only hook cannot represent a partial checkbox. Keep
            // its label/focus formatting while drawing an explicit mixed marker.
            context.theme.format_select_prompt_item(
                &mut text,
                &format!("◩ {}", highlight(&label, &indices, &match_style)),
                state.active == Some(i),
            )?;
        } else if state.multiple {
            context.theme.format_multi_select_prompt_item(
                &mut text,
                &highlight(&label, &indices, &match_style),
                selection == crate::SelectionState::Checked,
                state.active == Some(i),
            )?;
        } else {
            context.theme.format_select_prompt_item(
                &mut text,
                &highlight(&label, &indices, &match_style),
                state.active == Some(i),
            )?;
        }
        let mut row: Vec<_> = lines(&text, usize::MAX)
            .into_iter()
            .map(|line| format!(" {line}"))
            .collect();
        if row.is_empty() {
            row.push(" ".into());
        }
        if !state.search_fields.description() {
            return Ok(description::compose(
                row,
                items[i].description.as_deref(),
                context.layout,
                width,
            ));
        }
        let description_indices = description::normalized(items[i].description.as_deref())
            .map(|text| matches.indices(&text))
            .unwrap_or_default();
        Ok(description::compose_with_matches(
            row,
            items[i].description.as_deref(),
            context.layout,
            width,
            &description_indices,
            &match_style,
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
    let (mut blocks, _) = prepare(items, state, context, width, buttons.is_some())?;
    if let Some(mut buttons) = buttons {
        // Below-heading help is a separate block, never the target of inline choice insertion.
        if let Some(question) = blocks.heading.pop_if(|question| {
            console::measure_text_width(question) + 1 + console::measure_text_width(&buttons)
                <= width
        }) {
            buttons = format!("{question} {buttons}");
        }
        blocks.fit(budget, 1);
        return Ok(SelectionFrame {
            rows: blocks.finish([buttons], true, width),
            navigation: NavigationGeometry {
                effective_inline: true,
                ..Default::default()
            },
        });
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
    let mut navigation = NavigationGeometry::default();
    if state.page_navigation && !state.visible.is_empty() {
        navigation.page_up = page_target(
            state.visible[..active].iter().rev().copied(),
            available,
            &mut option,
        )?;
        navigation.page_down = page_target(
            state.visible[active + 1..].iter().copied(),
            available,
            &mut option,
        )?;
    }
    Ok(SelectionFrame {
        rows: blocks.finish(body, false, width),
        navigation,
    })
}

#[cfg(test)]
pub(crate) fn summary<T>(
    items: &[Item<T>],
    state: &State,
    prompt: &str,
    theme: &dyn Theme,
) -> Result<String> {
    summary_with_display(items, state, prompt, theme, None)
}

pub(crate) fn summary_with_display<T>(
    items: &[Item<T>],
    state: &State,
    prompt: &str,
    theme: &dyn Theme,
    display: DisplayText<'_>,
) -> Result<String> {
    let mut text = String::new();
    let prompt = display::text(display, DisplayRole::Question, prompt);
    if state.confirmation.is_some() {
        theme.format_confirm_prompt_selection(
            &mut text,
            &prompt,
            state.active.map(|index| index == 0),
        )?;
        return Ok(text);
    }
    if state.multiple {
        let labels: Vec<_> = items
            .iter()
            .zip(&state.selected)
            .filter(|(_, s)| **s)
            .map(|(i, _)| display::text(display, DisplayRole::AcceptedAnswer, &i.label))
            .collect();
        let refs: Vec<_> = labels.iter().map(String::as_str).collect();
        theme.format_multi_select_prompt_selection(&mut text, &prompt, &refs)?;
    } else if let Some(i) = state.active {
        theme.format_select_prompt_selection(
            &mut text,
            &prompt,
            &display::text(display, DisplayRole::AcceptedAnswer, &items[i].label),
        )?;
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{highlight, truncate, wrapped_lines};

    #[test]
    fn query_matches_cross_styled_label_fragments_and_restore_each_spans_base_style() {
        use crate::{RowSpan, SearchMode, search::Matches};
        let force = console::Style::new().force_styling(true);
        let green = force.clone().green();
        let blue = force.clone().blue();
        let dim = force.clone().dim();
        let yellow = force.clone().yellow();
        let render = |highlight_labels, match_style: &console::Style| {
            super::render_spans(
                vec![
                    RowSpan::new("user.", green.clone()).highlight_matches(),
                    RowSpan::new(" (managed)", dim.clone()),
                    RowSpan::new("email.tail", blue.clone()).highlight_matches(),
                    RowSpan::new(": r.em\x1b[31m\n", force.clone()),
                ],
                &mut Matches::new(SearchMode::Typeahead, "r.em"),
                highlight_labels,
                match_style,
            )
        };
        let highlighted = render(true, &yellow);
        assert_eq!(
            console::strip_ansi_codes(&highlighted),
            "user. (managed)email.tail: r.em "
        );
        assert!(highlighted.contains(&yellow.apply_to("r.").to_string()));
        assert!(highlighted.contains(&yellow.apply_to("em").to_string()));
        assert!(
            highlighted.contains("\x1b[0m\x1b[34mail.tail"),
            "{highlighted:?}"
        );
        assert!(highlighted.contains(&dim.apply_to(" (managed)").to_string()));
        assert!(highlighted.ends_with(": r.em "));
        assert!(!highlighted.contains("\x1b[31m"));
        let unhighlighted = render(false, &yellow);
        assert!(!unhighlighted.contains("\x1b[33m"));
        assert!(unhighlighted.contains(&blue.apply_to("email.tail").to_string()));
        // Color-disabled terminals retain the same text without inert ANSI boundaries.
        let plain = console::Style::new().force_styling(false);
        assert_eq!(
            super::render_spans(
                vec![
                    RowSpan::new("café.", plain.clone()).highlight_matches(),
                    RowSpan::new("名字", plain.clone()).highlight_matches(),
                ],
                &mut Matches::new(SearchMode::Typeahead, "É.名"),
                true,
                &plain
            ),
            "café.名字"
        );
    }

    fn page_items(count: usize) -> Vec<crate::state::Item<usize>> {
        (0..count)
            .map(|index| crate::state::Item {
                value: index,
                label: format!("Item {index}"),
                description: None,
                selected: false,
            })
            .collect()
    }

    fn page_frame(
        items: &[crate::state::Item<usize>],
        state: &crate::state::State,
        layout: &crate::PromptLayout,
        theme: &dyn dialoguer::theme::Theme,
        size: (usize, usize),
    ) -> super::SelectionFrame {
        super::frame_with_navigation(
            items,
            state,
            &super::RenderContext {
                display_text: None,
                report: true,
                prompt: &crate::layout::PromptMetadata::default(),
                layout,
                theme,
                counter: super::CounterPosition::None,
            },
            size.0,
            size.1,
        )
        .unwrap()
    }

    #[test]
    fn page_targets_use_fitted_body_rows_and_clamp_without_losing_checked_state() {
        use crate::{ContextPosition, PromptLayout, SearchMode, keyboard::Action, state::State};
        let items = page_items(20);
        let layout = PromptLayout {
            keybindings_position: ContextPosition::Hidden,
            ..Default::default()
        };
        let mut state = State::new(&items, SearchMode::Disabled, true, 0, items.len(), 0);
        state.page_navigation = true;
        state.selected[0] = true;
        let frame = page_frame(
            &items,
            &state,
            &layout,
            &dialoguer::theme::SimpleTheme,
            (7, 90),
        );
        assert_eq!(frame.navigation.page_down, Some(5));
        assert_eq!(frame.navigation.page_up, None);
        state.navigation = Some(frame.navigation);
        state.apply(Action::Page(1), &items);
        assert_eq!(state.active, Some(5));
        assert!(state.navigation.is_none());
        state.active = Some(19);
        state.navigation = Some(
            page_frame(
                &items,
                &state,
                &layout,
                &dialoguer::theme::SimpleTheme,
                (7, 90),
            )
            .navigation,
        );
        state.apply(Action::Page(1), &items);
        assert_eq!(state.active, Some(19));
        state.apply(Action::Page(-1), &items);
        assert_eq!(state.active, Some(14));
        assert!(state.selected[0]);
        state.search = SearchMode::Typeahead;
        state.navigation = Some(
            page_frame(
                &items,
                &state,
                &layout,
                &dialoguer::theme::SimpleTheme,
                (7, 90),
            )
            .navigation,
        );
        state.apply(Action::Text('z'), &items);
        assert!(state.navigation.is_none() && state.visible.is_empty());
        let frame = page_frame(
            &items,
            &state,
            &layout,
            &dialoguer::theme::SimpleTheme,
            (7, 90),
        );
        assert_eq!(frame.navigation.page_down, None);
        assert_eq!(frame.navigation.page_up, None);
    }

    #[test]
    fn page_size_accounts_for_description_rows_multiline_themes_and_oversized_items() {
        use crate::{ContextPosition, DescriptionPosition, PromptLayout, SearchMode, state::State};
        let mut items = page_items(20);
        for item in &mut items {
            item.description = Some("Detail".into());
        }
        let mut state = State::new(&items, SearchMode::Disabled, false, 0, items.len(), 0);
        state.page_navigation = true;
        for (position, target) in [
            (DescriptionPosition::Below, 2),
            (DescriptionPosition::Inline, 5),
        ] {
            let layout = PromptLayout {
                description_position: position,
                keybindings_position: ContextPosition::Hidden,
                ..Default::default()
            };
            assert_eq!(
                page_frame(
                    &items,
                    &state,
                    &layout,
                    &dialoguer::theme::SimpleTheme,
                    (7, 90)
                )
                .navigation
                .page_down,
                Some(target)
            );
        }
        struct TallTheme;
        impl dialoguer::theme::Theme for TallTheme {
            fn format_select_prompt_item(
                &self,
                f: &mut dyn std::fmt::Write,
                label: &str,
                _: bool,
            ) -> std::fmt::Result {
                write!(f, "{label}\na\nb\nc\nd\ne")
            }
        }
        let layout = PromptLayout {
            keybindings_position: ContextPosition::Hidden,
            ..Default::default()
        };
        for rows in 1..8 {
            let frame = page_frame(&items, &state, &layout, &TallTheme, (rows, 20));
            assert_eq!(frame.navigation.page_down, Some(1));
            assert!(frame.rows.len() <= rows.saturating_sub(1).max(1));
        }
    }

    #[test]
    fn paging_and_its_hints_follow_effective_inline_layout_and_measure_only_bounded_neighbors() {
        use crate::{ContextPosition, PromptLayout, SearchMode, state::State};
        let mut items = page_items(2);
        let mut state = State::new(&items, SearchMode::Disabled, false, 0, items.len(), 0);
        state.inline = true;
        state.page_navigation = true;
        state.vim_navigation = true;
        let frame = page_frame(
            &items,
            &state,
            &PromptLayout::default(),
            &dialoguer::theme::SimpleTheme,
            (24, 90),
        );
        assert!(frame.navigation.effective_inline);
        assert!(!frame.rows.join("\n").contains("PgUp/PgDn"));
        assert!(frame.rows.join("\n").contains("j/k"));
        items[0].description = Some("Detail".into());
        let frame = page_frame(
            &items,
            &state,
            &PromptLayout::default(),
            &dialoguer::theme::SimpleTheme,
            (24, 90),
        );
        assert!(!frame.navigation.effective_inline);
        assert!(frame.rows.join("\n").contains("PgUp/PgDn"));
        struct CountingTheme(std::cell::Cell<usize>);
        impl dialoguer::theme::Theme for CountingTheme {
            fn format_select_prompt_item(
                &self,
                f: &mut dyn std::fmt::Write,
                label: &str,
                _: bool,
            ) -> std::fmt::Result {
                self.0.set(self.0.get() + 1);
                f.write_str(label)
            }
        }
        let items = page_items(1000);
        let mut state = State::new(&items, SearchMode::Disabled, false, 0, items.len(), 500);
        let layout = PromptLayout {
            keybindings_position: ContextPosition::Hidden,
            ..Default::default()
        };
        let theme = CountingTheme(std::cell::Cell::new(0));
        page_frame(&items, &state, &layout, &theme, (7, 90));
        assert!(theme.0.get() <= 6);
        theme.0.set(0);
        state.page_navigation = true;
        let frame = page_frame(&items, &state, &layout, &theme, (7, 90));
        assert_eq!(frame.navigation.page_up, Some(495));
        assert_eq!(frame.navigation.page_down, Some(505));
        assert!(theme.0.get() <= 16);
    }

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

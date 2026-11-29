use super::*;
use crate::{
    CounterPosition, SearchMode,
    render::{self, RenderContext},
    state::{Item, State},
    theme::MinimalTheme,
};
use dialoguer::theme::{SimpleTheme, Theme};
use std::{cell::Cell, fmt};

fn items() -> Vec<Item<usize>> {
    [
        ("Same", "First detail"),
        ("Same", "Second detail"),
        ("Beta", "Secret detail"),
        ("Gamma", "Fourth detail"),
    ]
    .into_iter()
    .enumerate()
    .map(|(value, (label, description))| Item {
        value,
        label: label.into(),
        description: Some(description.into()),
        selected: false,
    })
    .collect()
}
fn state(items: &[Item<usize>], multiple: bool) -> State {
    State::new(items, SearchMode::Disabled, multiple, 0, items.len(), 0)
}
fn layout(position: DescriptionPosition) -> PromptLayout {
    PromptLayout {
        description_position: position,
        description_style: Style::new().force_styling(false),
        keybindings_position: ContextPosition::Hidden,
        ..Default::default()
    }
}
fn frame(
    items: &[Item<usize>],
    state: &State,
    layout: &PromptLayout,
    theme: &dyn Theme,
    size: (usize, usize),
) -> Vec<String> {
    let metadata = PromptMetadata {
        question: "Options".into(),
        help: None,
    };
    render::frame_configured(
        items,
        state,
        &RenderContext {
            display_text: None,
            report: true,
            prompt: &metadata,
            layout,
            theme,
            counter: CounterPosition::None,
        },
        size.0,
        size.1,
    )
    .unwrap()
}
fn plain(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|row| console::strip_ansi_codes(row).into_owned())
        .collect()
}

#[test]
fn description_matches_keep_their_own_style_and_never_highlight_or_sanitize_the_label_again() {
    let yellow = Style::new().yellow().force_styling(true);
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        let mut layout = layout(position);
        layout.description_style = Style::new().blue().dim().force_styling(true);
        let raw = "\x1b[41mCAFÉ\x1b[0m detail 界 e\u{301}";
        let normalized = description::normalized(Some(raw)).unwrap();
        let indices = crate::search::Matches::new(SearchMode::Typeahead, "é").indices(&normalized);
        let rows = description::compose_with_matches(
            vec![" label".into()],
            Some(raw),
            &layout,
            80,
            &indices,
            &yellow,
        );
        let text = rows.join("\n");
        assert!(text.contains("\x1b[33mÉ"));
        assert!(!text.contains("\x1b[41m"));
        assert!(text.contains("\x1b[34m") && text.contains("\x1b[2m"));
        let base = layout.description_style.apply_to("").to_string();
        let prefix = base.strip_suffix("\x1b[0m").unwrap();
        assert!(
            text.contains(&format!("É\x1b[m{prefix} detail")),
            "{text:?}"
        );
        assert!(plain(&rows).join("\n").contains("CAFÉ detail 界 e\u{301}"));
        assert!(!rows[0].starts_with("\x1b[33m"));
        for width in 1..30 {
            let rows = description::compose_with_matches(
                vec![" label".into()],
                Some(raw),
                &layout,
                width,
                &indices,
                &yellow,
            );
            // Final frame clipping owns the label budget; inline annotation must never displace it.
            assert!(console::strip_ansi_codes(&rows[0]).starts_with(" label"));
        }
    }
}

#[test]
fn description_only_search_retains_labels_and_summaries_without_label_highlights() {
    let options = items();
    let mut state = State::new(&options, SearchMode::Typeahead, false, 0, options.len(), 0);
    state.search_fields = crate::SearchFields::Description;
    for c in "second".chars() {
        state.apply(crate::keyboard::Action::Text(c), &options);
    }
    assert_eq!(state.visible, [1]);
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        let rows = frame(&options, &state, &layout(position), &SimpleTheme, (24, 90));
        let text = plain(&rows).join("\n");
        assert!(text.contains("Same") && text.contains("Second detail"));
    }
    assert_eq!(
        render::summary(&options, &state, "Picked", &SimpleTheme).unwrap(),
        "Picked: Same"
    );
}

#[test]
fn both_widgets_place_structured_descriptions_beside_or_below_their_labels() {
    let items = items();
    for multiple in [false, true] {
        for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
            let output = plain(&frame(
                &items,
                &state(&items, multiple),
                &layout(position),
                &SimpleTheme,
                (24, 120),
            ));
            if position == DescriptionPosition::Inline {
                assert_eq!(output.len(), 5);
                assert!(output[1].ends_with("Same - First detail"));
                assert!(output[2].ends_with("Same - Second detail"));
            } else {
                assert_eq!(output.len(), 9);
                assert_eq!(output[2], "     First detail");
                assert_eq!(output[4], "     Second detail");
            }
        }
    }
}

#[test]
fn defaults_dim_descriptions_and_legacy_layout_keeps_them_plain_below() {
    let mut layout = PromptLayout::default();
    assert_eq!(layout.description_position, DescriptionPosition::Below);
    layout.description_style = layout.description_style.force_styling(true);
    let rows = description::compose(vec![" label".into()], Some("detail"), &layout, 80);
    assert!(rows[1].contains("\x1b[2mdetail"));
    let legacy = PromptLayout::legacy();
    assert_eq!(
        description::compose(vec![" label".into()], Some("detail"), &legacy, 80),
        [" label", "     detail"]
    );
}

#[test]
fn empty_and_sanitized_empty_descriptions_add_neither_separators_nor_rows() {
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        for text in [None, Some(""), Some(" \n\t"), Some("\x1b[31m\x1b[0m")] {
            assert_eq!(
                description::compose(vec![" label".into()], text, &layout(position), 80),
                [" label"]
            );
        }
    }
}

#[test]
fn inline_annotations_ellipsize_only_the_description_after_budgeting_the_whole_label() {
    for (width, expected) in [
        (2, " L"),
        (3, " L"),
        (5, " L"),
        (6, " L - …"),
        (7, " L - l…"),
        (8, " L - lo…"),
        (9, " L - long"),
    ] {
        assert_eq!(
            description::compose(
                vec![" L".into()],
                Some("long"),
                &layout(DescriptionPosition::Inline),
                width
            ),
            [expected]
        );
    }
    assert_eq!(
        description::compose(
            vec![" a long label".into()],
            Some("detail"),
            &layout(DescriptionPosition::Inline),
            4
        ),
        [" a long label"]
    );
    let green = Style::new()
        .green()
        .force_styling(true)
        .apply_to("Label")
        .to_string();
    let label = format!(" {green}");
    let rows = description::compose(
        vec![label.clone()],
        Some("detail"),
        &layout(DescriptionPosition::Inline),
        10,
    );
    assert!(rows[0].starts_with(&label));
    assert_eq!(console::strip_ansi_codes(&rows[0]), " Label - …");
}

#[test]
fn inline_description_ellipsis_preserves_cjk_combining_marks_and_emoji() {
    for (text, width, expected) in [
        ("界面", 8, " L - 界…"),
        ("e\u{301}abc", 8, " L - e\u{301}a…"),
        ("❤️abc", 9, " L - ❤️a…"),
        ("👩‍👩‍👧‍👦abc", 9, " L - 👩‍👩‍👧‍👦a…"),
    ] {
        let rows = description::compose(
            vec![" L".into()],
            Some(text),
            &layout(DescriptionPosition::Inline),
            width,
        );
        assert_eq!(console::strip_ansi_codes(&rows[0]), expected);
        assert!(console::measure_text_width(&rows[0]) <= width);
    }
}

#[test]
fn descriptions_do_not_recolor_themed_labels_search_highlights_or_following_rows() {
    let yellow = Style::new()
        .yellow()
        .force_styling(true)
        .apply_to("a")
        .to_string();
    let label = format!("S{yellow}me");
    let theme = MinimalTheme {
        selected_label_style: Style::new().green().on_color256(236).force_styling(true),
        unselected_label_style: Style::new().cyan().italic().force_styling(true),
        ..Default::default()
    };
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        let mut layout = layout(position);
        layout.description_style = Style::new().dim().force_styling(true);
        for checked in [false, true] {
            for active in [false, true] {
                let mut text = String::new();
                theme
                    .format_multi_select_prompt_item(&mut text, &label, checked, active)
                    .unwrap();
                let base = format!(" {text}");
                let rows = description::compose(vec![base.clone()], Some("detail"), &layout, 100);
                assert!(rows[0].starts_with(&base));
                assert!(rows[0].contains(&yellow));
                let annotation = rows.last().unwrap();
                let expected = if position == DescriptionPosition::Inline {
                    " - detail"
                } else {
                    "detail"
                };
                assert!(annotation.contains(&format!("\x1b[m\x1b[2m{expected}\x1b[m")));
                assert!(annotation.ends_with("\x1b[m"));
            }
        }
        assert_eq!(
            description::compose(vec![" next".into()], None, &layout, 100),
            [" next"]
        );
    }
}

#[test]
fn description_separators_and_content_are_sanitized_before_styling() {
    let layout = PromptLayout {
        description_separator: "\x1b[31m | \x1b[0m".into(),
        ..layout(DescriptionPosition::Inline)
    };
    let rows = description::compose(
        vec![" label".into()],
        Some(" \x1b[2Jfirst\nline\t "),
        &layout,
        100,
    );
    assert_eq!(rows, [" label | first line"]);
    assert!(!rows[0].contains('\x1b'));
}

struct Multiline;
impl Theme for Multiline {
    fn format_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        _: bool,
    ) -> fmt::Result {
        write!(f, "{text}\ncontinued")
    }
}

#[test]
fn inline_width_budget_includes_custom_theme_prefixes_suffixes_and_outer_indent() {
    struct Decorated;
    impl Theme for Decorated {
        fn format_select_prompt_item(
            &self,
            f: &mut dyn fmt::Write,
            text: &str,
            _: bool,
        ) -> fmt::Result {
            write!(
                f,
                "{} {text} suffix",
                Style::new().blue().force_styling(true).apply_to("prefix")
            )
        }
    }
    let items = items();
    let rows = plain(&frame(
        &items,
        &state(&items, false),
        &layout(DescriptionPosition::Inline),
        &Decorated,
        (24, 24),
    ));
    assert_eq!(rows[1], " prefix Same suffix - …");
}

#[test]
fn multiline_item_themes_keep_their_rows_and_use_below_descriptions() {
    let items = items();
    let rows = plain(&frame(
        &items,
        &state(&items, false),
        &layout(DescriptionPosition::Inline),
        &Multiline,
        (24, 120),
    ));
    assert_eq!(&rows[1..4], [" Same", " continued", "     First detail"]);
}

#[test]
fn horizontal_choices_fall_back_for_nonempty_descriptions_in_either_position() {
    let mut items = items();
    let mut s = state(&items, false);
    s.inline = true;
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        let layout = PromptLayout {
            keybindings_position: ContextPosition::Footer,
            ..layout(position)
        };
        let rows = plain(&frame(&items, &s, &layout, &SimpleTheme, (24, 150)));
        assert_eq!(rows[0], "Options:");
        assert!(rows.last().unwrap().contains("↑↓ move"));
    }
    for item in &mut items {
        item.description = Some(" \n ".into());
    }
    let rows = plain(&frame(
        &items,
        &s,
        &layout(DescriptionPosition::Inline),
        &SimpleTheme,
        (24, 150),
    ));
    assert_eq!(rows.len(), 1);
    assert!(rows[0].contains("[> Same]"));
}

struct CountingTheme(Cell<usize>);
impl Theme for CountingTheme {
    fn format_select_prompt_item(
        &self,
        f: &mut dyn fmt::Write,
        text: &str,
        _: bool,
    ) -> fmt::Result {
        assert!(!text.contains("detail"));
        self.0.set(self.0.get() + 1);
        f.write_str(text)
    }
}

#[test]
fn scrolling_formats_only_visible_described_options_and_keeps_the_active_identity() {
    let items: Vec<_> = (0..30)
        .map(|value| Item {
            value,
            label: format!("Value {value}"),
            description: Some(format!("detail {value}")),
            selected: false,
        })
        .collect();
    let mut s = state(&items, false);
    s.active = Some(29);
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        let theme = CountingTheme(Cell::new(0));
        let rows = frame(&items, &s, &layout(position), &theme, (8, 100));
        assert!(theme.0.get() < 10);
        assert!(rows.join("\n").contains("Value 29"));
        assert!(!rows.join("\n").contains("Value 0"));
    }
}

#[test]
fn descriptions_share_prompt_context_counter_constraints_and_overflow_composition() {
    let items = items();
    let mut s = state(&items, true);
    s.min = 1;
    s.max = 2;
    s.selected[0] = true;
    let metadata = PromptMetadata {
        question: "Options".into(),
        help: Some("Context hint".into()),
    };
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        for help_position in [ContextPosition::Inline, ContextPosition::Footer] {
            for overflow in [HeadingOverflow::Wrap, HeadingOverflow::Truncate] {
                let layout = PromptLayout {
                    help_position,
                    help_style: Style::new().force_styling(false),
                    constraint_hints_position: ContextPosition::Footer,
                    heading_overflow: overflow,
                    description_separator: " :: ".into(),
                    ..layout(position)
                };
                let rows = plain(
                    &render::frame_configured(
                        &items,
                        &s,
                        &RenderContext {
                            display_text: None,
                            report: true,
                            prompt: &metadata,
                            layout: &layout,
                            theme: &SimpleTheme,
                            counter: CounterPosition::Prompt,
                        },
                        24,
                        120,
                    )
                    .unwrap(),
                );
                assert!(
                    rows.iter()
                        .any(|row| row.contains("Options") && row.contains("1/2"))
                );
                assert!(rows.join("\n").contains("Context hint"));
                assert!(rows.join("\n").contains("Select between 1 and 2"));
                assert!(!rows.join("\n").contains("Enter confirm"));
                if position == DescriptionPosition::Inline {
                    assert!(rows.iter().any(|row| row.ends_with("Same :: First detail")));
                } else {
                    assert!(rows.iter().any(|row| row == "     First detail"));
                }
            }
        }
    }
}

#[test]
fn narrow_described_frames_do_not_wrap_options_or_exceed_the_terminal() {
    let items = items();
    for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
        for multiple in [false, true] {
            for rows in 1..8 {
                for cols in 1..50 {
                    let output = frame(
                        &items,
                        &state(&items, multiple),
                        &layout(position),
                        &SimpleTheme,
                        (rows, cols),
                    );
                    assert!(output.len() <= rows.saturating_sub(1).max(1));
                    assert!(
                        output
                            .iter()
                            .all(|row| console::measure_text_width(row) < cols)
                    );
                    if position == DescriptionPosition::Inline && rows == 7 {
                        assert!(output.len() <= 5);
                    }
                }
            }
        }
    }
}

#[test]
fn heading_wrap_does_not_wrap_inline_option_descriptions() {
    let mut items = items();
    for item in &mut items {
        item.description = Some(
            "A long explanatory description that cannot possibly fit on one short option row"
                .into(),
        );
    }
    let layout = PromptLayout {
        heading_overflow: HeadingOverflow::Wrap,
        ..layout(DescriptionPosition::Inline)
    };
    for multiple in [false, true] {
        let rows = plain(&frame(
            &items,
            &state(&items, multiple),
            &layout,
            &SimpleTheme,
            (24, 30),
        ));
        assert_eq!(rows.len(), 5);
        assert!(rows[1..].iter().all(|row| row.ends_with('…')));
    }
}

#[test]
fn moved_keyboard_hints_and_footer_counters_keep_their_roles_with_inline_descriptions() {
    let items = items();
    let mut s = state(&items, true);
    s.min = 1;
    s.max = 2;
    s.selected[0] = true;
    let metadata = PromptMetadata {
        question: "Options".into(),
        help: Some("Context hint".into()),
    };
    let layout = PromptLayout {
        help_position: ContextPosition::Footer,
        keybindings_position: ContextPosition::Below,
        constraint_hints_position: ContextPosition::Footer,
        ..layout(DescriptionPosition::Inline)
    };
    let rows = plain(
        &render::frame_configured(
            &items,
            &s,
            &RenderContext {
                display_text: None,
                report: true,
                prompt: &metadata,
                layout: &layout,
                theme: &SimpleTheme,
                counter: CounterPosition::Footer,
            },
            24,
            120,
        )
        .unwrap(),
    );
    let keys = rows
        .iter()
        .position(|row| row.contains("Enter confirm"))
        .unwrap();
    let option = rows
        .iter()
        .position(|row| row.ends_with("Same - First detail"))
        .unwrap();
    assert!(keys < option);
    assert_eq!(rows.last().unwrap(), "1/2");
    assert!(rows.iter().any(|row| row == "Context hint"));
}

fn description_words_are_not_searchable(mode: SearchMode) {
    let items = items();
    let mut s = State::new(&items, mode, false, 0, 4, 0);
    for c in "secret".chars() {
        s.apply(crate::keyboard::Action::Text(c), &items);
    }
    assert!(s.visible.is_empty());
    s.apply(crate::keyboard::Action::Escape, &items);
    for c in "same".chars() {
        s.apply(crate::keyboard::Action::Text(c), &items);
    }
    assert_eq!(s.visible, [0, 1]);
    let rows = plain(&frame(
        &items,
        &s,
        &layout(DescriptionPosition::Inline),
        &SimpleTheme,
        (24, 120),
    ));
    assert!(rows[1].ends_with("Same - First detail"));
    assert!(rows[2].ends_with("Same - Second detail"));
}

#[test]
fn substring_filtering_ignores_descriptions_and_preserves_duplicate_label_identity() {
    description_words_are_not_searchable(SearchMode::Typeahead);
}

#[cfg(feature = "fuzzy")]
#[test]
fn fuzzy_filtering_ignores_descriptions_and_displays_them_by_original_identity() {
    description_words_are_not_searchable(SearchMode::Fuzzy);
    let mut items = items();
    for (item, label) in items.iter_mut().zip(["xxab", "ab", "ab", "other"]) {
        item.label = label.into();
    }
    let mut s = State::new(&items, SearchMode::Fuzzy, false, 0, 4, 2);
    for c in "ab".chars() {
        s.apply(crate::keyboard::Action::Text(c), &items);
    }
    assert_eq!(s.visible, [1, 2, 0]);
    assert_eq!(s.active, Some(2));
    let rows = plain(&frame(
        &items,
        &s,
        &layout(DescriptionPosition::Inline),
        &SimpleTheme,
        (24, 120),
    ));
    assert!(rows[1].ends_with("ab - Second detail"));
    assert!(rows[2].ends_with("ab - Secret detail"));
    assert!(rows[3].ends_with("xxab - First detail"));
}

use crate::{
    Error, SearchMode,
    interaction::drive,
    keyboard::{Action, decode},
    render,
    state::{Item, Outcome, State, validate},
};
use console::Key;
use dialoguer::theme::{SimpleTheme, Theme};

fn items() -> Vec<Item<usize>> {
    ["Alpha", "Beta", "Alpine", "Delta"]
        .into_iter()
        .enumerate()
        .map(|(value, label)| Item {
            value,
            label: label.into(),
            description: None,
            selected: false,
        })
        .collect()
}

fn state(multiple: bool) -> State {
    State::new(&items(), SearchMode::Typeahead, multiple, 0, 4, 0)
}

fn type_query(state: &mut State, query: &str) {
    for c in query.chars() {
        state.apply(Action::Text(c), &items());
    }
}

#[test]
fn navigation_wraps_in_both_directions() {
    for multiple in [false, true] {
        let mut s = state(multiple);
        s.apply(Action::Move(-1), &items());
        assert_eq!(s.active, Some(3));
        s.apply(Action::Move(1), &items());
        assert_eq!(s.active, Some(0));
    }
}

#[test]
fn typeahead_matches_labels_case_insensitively_in_input_order() {
    let mut s = state(false);
    type_query(&mut s, "AL");
    assert_eq!(s.visible, [0, 2]);
    s.apply(Action::Move(1), &items());
    assert_eq!(s.active, Some(2));
}

#[test]
fn an_active_original_item_survives_filtering_when_still_visible() {
    let mut s = state(false);
    s.active = Some(2);
    type_query(&mut s, "al");
    assert_eq!(s.active, Some(2));
}

#[test]
fn filtering_out_the_active_item_highlights_the_first_match() {
    let mut s = state(false);
    type_query(&mut s, "beta");
    assert_eq!(s.active, Some(1));
}

#[test]
fn no_matches_prevents_single_confirmation_and_navigation() {
    let mut s = state(false);
    type_query(&mut s, "zzz");
    assert!(s.visible.is_empty());
    assert_eq!(s.active, None);
    assert_eq!(s.apply(Action::Confirm, &items()), Outcome::Continue);
    s.apply(Action::Move(-1), &items());
    assert_eq!(s.active, None);
    s.apply(Action::Escape, &items());
    assert_eq!(s.active, Some(0));
}

#[test]
fn escape_clears_the_query_before_cancelling() {
    for multiple in [false, true] {
        let mut s = state(multiple);
        type_query(&mut s, "a");
        assert_eq!(s.apply(Action::Escape, &items()), Outcome::Continue);
        assert!(s.query.is_empty());
        assert_eq!(s.apply(Action::Escape, &items()), Outcome::Cancel);
    }
}

#[test]
fn control_c_cancels_even_with_a_nonempty_query() {
    let mut s = state(true);
    type_query(&mut s, "beta");
    assert_eq!(
        s.apply(decode(Key::CtrlC, true, s.search), &items()),
        Outcome::Cancel
    );
}

#[test]
fn backspace_removes_a_unicode_scalar_and_handles_an_empty_query() {
    let mut s = state(false);
    type_query(&mut s, "aé");
    s.apply(Action::Backspace, &items());
    assert_eq!(s.query, "a");
    s.apply(Action::Backspace, &items());
    s.apply(Action::Backspace, &items());
    assert_eq!(s.visible, [0, 1, 2, 3]);
}

#[test]
fn a_single_selection_can_be_confirmed_without_search() {
    let mut s = state(false);
    assert_eq!(s.apply(Action::Confirm, &items()), Outcome::Accept);
}

#[test]
fn toggling_twice_restores_the_original_selection() {
    let mut s = state(true);
    s.apply(Action::Toggle, &items());
    assert!(s.selected[0]);
    s.apply(Action::Toggle, &items());
    assert_eq!(s.count(), 0);
}

#[test]
fn selecting_at_maximum_is_rejected_but_deselection_is_allowed() {
    let mut s = state(true);
    s.max = 1;
    s.apply(Action::Toggle, &items());
    s.apply(Action::Move(1), &items());
    s.apply(Action::Toggle, &items());
    assert_eq!(s.count(), 1);
    assert!(s.feedback.is_some());
    s.apply(Action::Move(-1), &items());
    s.apply(Action::Toggle, &items());
    assert_eq!(s.count(), 0);
}

#[test]
fn confirmation_requires_a_valid_selection_count() {
    let mut s = state(true);
    s.min = 1;
    s.max = 2;
    assert_eq!(s.apply(Action::Confirm, &items()), Outcome::Continue);
    s.apply(Action::Toggle, &items());
    assert_eq!(s.apply(Action::Confirm, &items()), Outcome::Accept);
    s.apply(Action::Invert, &items());
    assert_eq!(s.count(), 3);
    assert_eq!(s.apply(Action::Confirm, &items()), Outcome::Continue);
    assert!(s.feedback.is_some());
}

#[test]
fn selection_persists_when_options_disappear_and_reappear() {
    let mut s = state(true);
    s.apply(Action::Toggle, &items());
    type_query(&mut s, "beta");
    s.apply(Action::Toggle, &items());
    s.apply(Action::Escape, &items());
    assert_eq!(s.selected, [true, true, false, false]);
}

#[test]
fn inversion_complements_hidden_items_and_is_an_involution() {
    let mut s = state(true);
    s.apply(Action::Toggle, &items());
    type_query(&mut s, "beta");
    s.apply(Action::Invert, &items());
    assert_eq!(s.selected, [false, true, true, true]);
    s.apply(Action::Invert, &items());
    assert_eq!(s.selected, [true, false, false, false]);
}

#[test]
fn an_empty_filtered_view_still_allows_inversion_and_multi_confirmation() {
    let mut s = state(true);
    type_query(&mut s, "zzz");
    s.apply(Action::Toggle, &items());
    assert_eq!(s.count(), 0);
    s.apply(Action::Invert, &items());
    assert_eq!(s.count(), 4);
    assert_eq!(s.apply(Action::Confirm, &items()), Outcome::Accept);
}

#[test]
fn key_mapping_is_centralized_and_control_characters_never_enter_search() {
    for multiple in [true, false] {
        for search in [SearchMode::Disabled, SearchMode::Typeahead] {
            assert_eq!(decode(Key::ArrowUp, multiple, search), Action::Move(-1));
            assert_eq!(decode(Key::ArrowDown, multiple, search), Action::Move(1));
            assert_eq!(decode(Key::Enter, multiple, search), Action::Confirm);
            assert_eq!(decode(Key::Escape, multiple, search), Action::Escape);
            for key in [
                Key::Tab,
                Key::BackTab,
                Key::Char('\t'),
                Key::Char('\0'),
                Key::Char('\n'),
            ] {
                assert_eq!(decode(key, multiple, search), Action::Ignore);
            }
        }
    }
    assert_eq!(
        decode(Key::Char('/'), false, SearchMode::Typeahead),
        Action::Text('/')
    );
    assert_eq!(
        decode(Key::Char('é'), true, SearchMode::Typeahead),
        Action::Text('é')
    );
    assert_eq!(
        decode(Key::Char('a'), false, SearchMode::Disabled),
        Action::Ignore
    );
    assert_eq!(
        decode(Key::Backspace, false, SearchMode::Disabled),
        Action::Ignore
    );
    assert_eq!(
        decode(Key::Backspace, false, SearchMode::Typeahead),
        Action::Backspace
    );
}

#[test]
fn space_and_inversion_bindings_depend_on_widget_kind() {
    for search in [SearchMode::Disabled, SearchMode::Typeahead] {
        assert_eq!(decode(Key::Char(' '), true, search), Action::Toggle);
        for key in [Key::Home, Key::Char('\u{1}')] {
            assert_eq!(decode(key, true, search), Action::Invert);
        }
        assert_eq!(decode(Key::Home, false, search), Action::Ignore);
    }
    assert_eq!(
        decode(Key::Char(' '), false, SearchMode::Typeahead),
        Action::Text(' ')
    );
}

#[test]
fn invalid_configuration_is_rejected_before_terminal_interaction() {
    assert!(matches!(
        validate::<()>(&[], 0, &[], 0, 1),
        Err(Error::Empty)
    ));
    for (default, defaults, min, max) in [
        (4, vec![], 0, 4),
        (0, vec![4], 0, 4),
        (0, vec![], 3, 2),
        (0, vec![], 5, 6),
    ] {
        assert!(matches!(
            validate(&items(), default, &defaults, min, max),
            Err(Error::Configuration(_))
        ));
    }
    let mut options = items();
    options[0].selected = true;
    assert!(validate(&options, 0, &[0], 0, 0).is_err());
    assert!(validate(&options, 0, &[0, 0], 2, 100).is_ok());
}

#[test]
fn descriptions_do_not_participate_in_matching() {
    let mut options = items();
    options[0].description = Some("invisible".into());
    let mut s = state(false);
    for c in "invisible".chars() {
        s.apply(Action::Text(c), &options);
    }
    assert!(s.visible.is_empty());
}

#[test]
fn frames_show_only_constraint_errors_without_a_search_row_or_default_counter() {
    let mut options = items();
    options[0].description = Some("Context".into());
    let mut s = state(true);
    s.min = 2;
    s.max = 3;
    let frame = render::frame(
        &options,
        &s,
        "Packages",
        &SimpleTheme,
        24,
        100,
        crate::CounterPosition::None,
    )
    .unwrap()
    .join("\n");
    for text in ["Packages", "Context", "at least 2", "Ctrl+A"] {
        assert!(frame.contains(text), "{frame}");
    }
    assert!(!frame.contains("up to 3"));
    assert!(!frame.contains("/3") && !frame.contains("Search:"));
    assert!(frame.find("Delta").unwrap() < frame.find("Select at least 2").unwrap());
    assert!(frame.find("Select at least 2").unwrap() < frame.find("Ctrl+A").unwrap());
    s.apply(Action::Toggle, &options);
    s.apply(Action::Move(1), &options);
    s.apply(Action::Toggle, &options);
    let frame = render::frame(
        &options,
        &s,
        "Packages",
        &SimpleTheme,
        24,
        100,
        crate::CounterPosition::None,
    )
    .unwrap()
    .join("\n");
    assert!(!frame.contains("/3"));
    assert!(!frame.contains("Select at least") && !frame.contains("Select up to"));

    s.apply(Action::Toggle, &options);
    s.apply(Action::Move(-1), &options);
    s.apply(Action::Toggle, &options);
    s.apply(Action::Invert, &options);
    let frame = render::frame(
        &options,
        &s,
        "Packages",
        &SimpleTheme,
        24,
        100,
        crate::CounterPosition::None,
    )
    .unwrap()
    .join("\n");
    assert!(!frame.contains("/3"));
    assert!(frame.contains("Select up to 3"));
    assert!(!frame.contains("Select at least"));
}

#[test]
fn a_scrolling_frame_keeps_the_active_item_visible() {
    let mut s = state(false);
    s.active = Some(3);
    let frame = render::frame(
        &items(),
        &s,
        "Pick",
        &SimpleTheme,
        5,
        80,
        crate::CounterPosition::None,
    )
    .unwrap()
    .join("\n");
    assert!(frame.contains("Delta"));
    assert!(!frame.contains("Alpha"));
}

#[test]
fn counters_are_inline_with_either_the_question_or_the_keybindings() {
    for position in [
        crate::CounterPosition::Prompt,
        crate::CounterPosition::Footer,
    ] {
        let mut s = state(true);
        s.apply(Action::Toggle, &items());
        let frame =
            render::frame(&items(), &s, "Packages", &SimpleTheme, 24, 140, position).unwrap();
        let counter = frame.iter().find(|line| line.contains("1/4")).unwrap();
        if position == crate::CounterPosition::Prompt {
            assert!(counter.starts_with("Packages:"));
        } else {
            assert!(counter.starts_with("1/4"));
            assert!(counter.contains("↑↓"));
            assert!(counter.find("1/4").unwrap() < counter.find("↑↓").unwrap());
        }
        assert_eq!(frame.iter().filter(|line| line.contains("1/4")).count(), 1);
    }
}

#[test]
fn option_rows_have_one_extra_leading_space() {
    let s = state(false);
    let frame = render::frame(
        &items(),
        &s,
        "Packages",
        &SimpleTheme,
        24,
        80,
        crate::CounterPosition::None,
    )
    .unwrap();
    assert_eq!(frame[1], " > Alpha");
    assert!(frame.iter().any(|line| line == "   Beta"));
}

#[test]
fn inline_navigation_and_choice_shortcuts_are_decoded_centrally() {
    let mut s = state(false);
    s.search = SearchMode::Disabled;
    s.shortcuts = vec![('y', 0), ('n', 1)];
    assert_eq!(
        crate::keyboard::decode_for_state(Key::ArrowLeft, &s),
        Action::Ignore
    );
    s.inline = true;
    assert_eq!(
        crate::keyboard::decode_for_state(Key::ArrowLeft, &s),
        Action::Move(-1)
    );
    assert_eq!(
        crate::keyboard::decode_for_state(Key::ArrowRight, &s),
        Action::Move(1)
    );
    for key in ['y', 'Y'] {
        assert_eq!(
            crate::keyboard::decode_for_state(Key::Char(key), &s),
            Action::Choose(0)
        );
    }
    for key in ['n', 'N'] {
        assert_eq!(
            crate::keyboard::decode_for_state(Key::Char(key), &s),
            Action::Choose(1)
        );
    }
    for key in [Key::Tab, Key::Char('\t'), Key::Char('\u{1}')] {
        assert_eq!(crate::keyboard::decode_for_state(key, &s), Action::Ignore);
    }
    s.search = SearchMode::Typeahead;
    assert_eq!(
        crate::keyboard::decode_for_state(Key::Char('y'), &s),
        Action::Text('y')
    );
}

#[test]
fn shortcut_configuration_rejects_ambiguous_keys_and_search_conflicts() {
    use crate::state::validate_shortcuts;
    assert!(validate_shortcuts(2, SearchMode::Disabled, &[('y', 0), ('n', 1)]).is_ok());
    for shortcuts in [
        vec![('y', 2)],
        vec![('y', 0), ('Y', 1)],
        vec![(' ', 0)],
        vec![('\t', 0)],
        vec![('é', 0)],
    ] {
        assert!(matches!(
            validate_shortcuts(2, SearchMode::Disabled, &shortcuts),
            Err(Error::Configuration(_))
        ));
    }
    assert!(validate_shortcuts(2, SearchMode::Typeahead, &[('y', 0)]).is_err());
    assert!(validate_shortcuts(2, SearchMode::Typeahead, &[]).is_ok());
}

struct ButtonLabels;
impl Theme for ButtonLabels {
    fn format_select_prompt_item(
        &self,
        f: &mut dyn std::fmt::Write,
        text: &str,
        _: bool,
    ) -> std::fmt::Result {
        f.write_str(text)
    }
}

#[test]
fn inline_buttons_share_the_question_row_and_advertise_shortcuts() {
    let mut s = state(false);
    s.inline = true;
    s.search = SearchMode::Disabled;
    s.shortcuts = vec![('a', 0), ('b', 1)];
    let frame = render::frame(
        &items(),
        &s,
        "Pick",
        &ButtonLabels,
        24,
        100,
        crate::CounterPosition::None,
    )
    .unwrap();
    assert_eq!(frame[0], "Pick: [Alpha] [Beta] [Alpine] [Delta]");
    assert_eq!(frame.len(), 2);
    assert!(frame[1].contains("←→ move") && frame[1].contains("A/B choose"));
}

#[test]
fn inline_buttons_fall_back_to_the_list_for_descriptions_or_insufficient_width() {
    let mut s = state(false);
    s.inline = true;
    let frame = render::frame(
        &items(),
        &s,
        "Pick",
        &ButtonLabels,
        24,
        20,
        crate::CounterPosition::None,
    )
    .unwrap();
    assert_eq!(frame[0], "Pick:");
    assert_eq!(frame[1], " Alpha");
    let mut options = items();
    options[0].description = Some("Context".into());
    let frame = render::frame(
        &options,
        &s,
        "Pick",
        &ButtonLabels,
        24,
        100,
        crate::CounterPosition::None,
    )
    .unwrap();
    assert!(frame.iter().any(|line| line.contains("Context")));
    assert_eq!(frame[1], " Alpha");
}

#[test]
fn inline_frames_keep_buttons_visible_within_small_terminal_dimensions() {
    let mut s = state(false);
    s.inline = true;
    for rows in 1..8 {
        for cols in 1..65 {
            let frame = render::frame(
                &items(),
                &s,
                "Pick",
                &ButtonLabels,
                rows,
                cols,
                crate::CounterPosition::None,
            )
            .unwrap();
            assert!(frame.len() <= rows.saturating_sub(1).max(1));
            assert!(
                frame
                    .iter()
                    .all(|line| console::measure_text_width(line) < cols)
            );
        }
    }
}

#[test]
fn a_footer_counter_keeps_the_last_binding_readable_at_ninety_columns() {
    let frame = render::frame(
        &items(),
        &state(true),
        "Packages",
        &SimpleTheme,
        24,
        90,
        crate::CounterPosition::Footer,
    )
    .unwrap();
    let footer = console::strip_ansi_codes(frame.last().unwrap());
    assert!(footer.starts_with("0/4"));
    assert!(!footer.contains("selected"));
    assert!(footer.ends_with("Esc clear/cancel"));
}

#[test]
fn frames_stay_within_tiny_terminal_geometry() {
    let mut options = items();
    options[0].label = "界界界\nunsafe\u{1b}[2J".into();
    for rows in 1..10 {
        for cols in 1..20 {
            let frame = render::frame(
                &options,
                &state(true),
                "Very long prompt",
                &SimpleTheme,
                rows,
                cols,
                crate::CounterPosition::None,
            )
            .unwrap();
            assert!(frame.len() <= rows.saturating_sub(1).max(1));
            assert!(frame.iter().all(|s| console::measure_text_width(s) < cols));
            assert!(
                !frame
                    .iter()
                    .any(|s| s.contains('\n') || s.contains("\u{1b}[2J"))
            );
        }
    }
}

#[test]
fn a_no_results_frame_explains_the_empty_view() {
    let mut s = state(false);
    type_query(&mut s, "zzz");
    assert!(
        render::frame(
            &items(),
            &s,
            "",
            &SimpleTheme,
            24,
            80,
            crate::CounterPosition::None
        )
        .unwrap()
        .join("\n")
        .contains("No matching options")
    );
}

#[test]
fn final_multi_summaries_follow_original_order() {
    let mut s = state(true);
    s.visible.reverse();
    s.selected = vec![true, false, true, false];
    assert_eq!(
        render::summary(&items(), &s, "Picked", &SimpleTheme).unwrap(),
        "Picked: Alpha, Alpine"
    );
}

struct BrokenTheme;

#[test]
fn vim_keys_are_opt_in_and_never_steal_search_text_even_from_an_empty_query() {
    for multiple in [false, true] {
        let mut s = state(multiple);
        s.search = SearchMode::Disabled;
        assert_eq!(
            crate::keyboard::decode_for_state(Key::Char('j'), &s),
            Action::Ignore
        );
        s.vim_navigation = true;
        assert_eq!(
            crate::keyboard::decode_for_state(Key::Char('j'), &s),
            Action::Move(1)
        );
        assert_eq!(
            crate::keyboard::decode_for_state(Key::Char('k'), &s),
            Action::Move(-1)
        );
        for query in ["", "already"] {
            s.query = query.into();
            s.search = SearchMode::Typeahead;
            assert_eq!(
                crate::keyboard::decode_for_state(Key::Char('j'), &s),
                Action::Text('j')
            );
            assert_eq!(
                crate::keyboard::decode_for_state(Key::Char('k'), &s),
                Action::Text('k')
            );
            assert_eq!(
                crate::keyboard::decode_for_state(Key::Tab, &s),
                Action::Ignore
            );
            assert_eq!(
                crate::keyboard::decode_for_state(Key::Char('\t'), &s),
                Action::Ignore
            );
        }
    }
}

#[test]
fn searching_configured_fields_uses_whole_queries_and_preserves_hidden_selection_identity() {
    use crate::SearchFields;
    let mut options = items();
    options[0].description = Some("  Secret 界 e\u{301}  ".into());
    options[0].label = "Secret".into();
    options[1].description = Some("\x1b[31mSecret\x1b[0m".into());
    options[2].description = Some("Alpha".into());
    for fields in [SearchFields::Description, SearchFields::LabelAndDescription] {
        let mut s = State::new(&options, SearchMode::Typeahead, true, 0, options.len(), 1);
        s.search_fields = fields;
        s.selected[2] = true;
        for c in "secret".chars() {
            s.apply(Action::Text(c), &options);
        }
        assert_eq!(s.visible, [0, 1]);
        assert_eq!(s.active, Some(1));
        assert!(s.selected[2]);
        s.apply(Action::Escape, &options);
        assert_eq!(s.visible, [0, 1, 2, 3]);
        for c in "AlphaSecret".chars() {
            s.apply(Action::Text(c), &options);
        }
        assert!(s.visible.is_empty());
    }
    options[0].label = "\x1b[31mOnly\x1b[0m".into();
    for fields in [SearchFields::Label, SearchFields::LabelAndDescription] {
        let mut s = State::new(&options, SearchMode::Typeahead, false, 0, options.len(), 0);
        s.search_fields = fields;
        for c in "31m".chars() {
            s.apply(Action::Text(c), &options);
        }
        assert_eq!(s.visible.contains(&0), fields == SearchFields::Label);
    }
}

#[cfg(feature = "fuzzy")]
#[test]
fn fuzzy_field_scores_choose_the_best_match_and_break_ties_by_original_item_order() {
    use crate::SearchFields;
    let mut options = items();
    options[0].label = "abc".into();
    options[0].description = Some("abc".into());
    options[1].label = "unrelated".into();
    options[1].description = Some("abc".into());
    options[2].label = "abc".into();
    options[2].description = Some("unrelated".into());
    options[3].label = "qqqqqq".into();
    let mut s = State::new(&options, SearchMode::Fuzzy, true, 0, options.len(), 1);
    s.search_fields = SearchFields::LabelAndDescription;
    s.vim_navigation = true;
    s.selected[3] = true;
    for c in "abc".chars() {
        s.apply(Action::Text(c), &options);
    }
    assert_eq!(s.visible, [0, 1, 2]);
    assert_eq!(s.active, Some(1));
    assert!(s.selected[3]);
    assert_eq!(
        crate::keyboard::decode_for_state(Key::Char('j'), &s),
        Action::Text('j')
    );
    s.apply(Action::Escape, &options);
    s.search_fields = SearchFields::Description;
    for item in &mut options {
        item.description = None;
    }
    s.apply(Action::Text('x'), &options);
    assert!(s.visible.is_empty() && s.active.is_none());
    assert!(s.selected[3]);
}
impl Theme for BrokenTheme {
    fn format_select_prompt(&self, _: &mut dyn std::fmt::Write, _: &str) -> std::fmt::Result {
        Err(std::fmt::Error)
    }
}

#[test]
fn multiline_theme_output_is_budgeted_and_only_the_viewport_is_formatted() {
    struct MultilineTheme(std::cell::Cell<usize>);
    impl Theme for MultilineTheme {
        fn format_select_prompt_item(
            &self,
            f: &mut dyn std::fmt::Write,
            text: &str,
            active: bool,
        ) -> std::fmt::Result {
            self.0.set(self.0.get() + 1);
            write!(f, "{} {text}\nsecond line", if active { ">" } else { " " })
        }
    }
    let theme = MultilineTheme(std::cell::Cell::new(0));
    let frame = render::frame(
        &items(),
        &state(false),
        "Pick",
        &theme,
        6,
        80,
        crate::CounterPosition::None,
    )
    .unwrap();
    assert!(frame.len() <= 5);
    assert!(frame.join("\n").contains("> Alpha"));
    assert!(theme.0.get() < items().len());
}

#[test]
fn custom_theme_failures_remain_typed_errors() {
    assert!(matches!(
        render::frame(
            &items(),
            &state(false),
            "",
            &BrokenTheme,
            24,
            80,
            crate::CounterPosition::None
        ),
        Err(Error::Theme(_))
    ));
}

#[test]
fn the_scripted_loop_uses_real_keyboard_and_state_logic() {
    let mut keys = [Key::Char('b'), Key::Enter].into_iter();
    let mut s = state(false);
    let mut frames = 0;
    assert!(
        drive(
            &items(),
            &mut s,
            || Ok(keys.next().unwrap()),
            |_| {
                frames += 1;
                Ok(())
            }
        )
        .unwrap()
    );
    assert_eq!(s.active, Some(1));
    assert_eq!(frames, 2);
}

#[test]
fn the_scripted_loop_propagates_input_and_output_failures() {
    let mut s = state(false);
    assert!(matches!(
        drive(
            &items(),
            &mut s,
            || Err(std::io::Error::other("read failure").into()),
            |_| Ok(())
        ),
        Err(Error::Io(_))
    ));
    assert!(matches!(
        drive(
            &items(),
            &mut s,
            || panic!("must not read after failed draw"),
            |_| Err(std::io::Error::other("write failure").into())
        ),
        Err(Error::Io(_))
    ));
}

#[test]
fn the_scripted_loop_returns_cancellation_without_accepting() {
    assert!(!drive(&items(), &mut state(false), || Ok(Key::Escape), |_| Ok(())).unwrap());
}

#[cfg(feature = "fuzzy")]
#[test]
fn fuzzy_filtering_ranks_matches_without_losing_selection_identity() {
    let mut options = items();
    options[0].label = "xxab".into();
    options[1].label = "ab".into();
    options[2].label = "ab".into();
    let mut s = State::new(&options, SearchMode::Fuzzy, true, 0, 4, 0);
    s.apply(Action::Toggle, &options);
    for c in "ab".chars() {
        s.apply(Action::Text(c), &options);
    }
    assert_eq!(s.visible, [1, 2, 0]);
    assert!(s.selected[0]);
    assert_eq!(s.active, Some(0));
    s.apply(Action::Escape, &options);
    assert_eq!(s.visible, [0, 1, 2, 3]);
    assert!(s.selected[0]);
    for c in "zzzz".chars() {
        s.apply(Action::Text(c), &options);
    }
    assert!(s.visible.is_empty());
}

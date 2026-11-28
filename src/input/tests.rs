use super::*;
use crate::{ContextPosition, DefaultDisplay, InputPosition, theme::MinimalTheme};
use console::Style;
use std::{
    cell::{Cell, RefCell},
    fmt,
};
use unicode_segmentation::UnicodeSegmentation;

fn simulate<T: FromStr>(input: Input<'_, T>, keys: Vec<Key>) -> Result<Option<Answer<T>>>
where
    T::Err: ToString,
{
    let Input {
        default,
        default_text,
        initial,
        allow_empty,
        validators,
        ..
    } = input;
    let mut editor = Editor::new(initial);
    let mut submission = Submission {
        default,
        validators,
        allow_empty,
    };
    let mut keys = keys.into_iter();
    drive(
        &mut editor,
        &mut submission,
        default_text.as_deref(),
        || Ok(keys.next().expect("unexpected extra key requested")),
        |_| Ok(()),
    )
}
fn layout() -> PromptLayout {
    PromptLayout {
        keybindings_position: ContextPosition::Hidden,
        help_style: Style::new().force_styling(false),
        input_ghost_style: Style::new().force_styling(false),
        ..Default::default()
    }
}
fn prompt(help: Option<&str>) -> PromptMetadata {
    PromptMetadata {
        question: "Owner".into(),
        help: help.map(str::to_owned),
    }
}
fn plain(frame: &view::InputFrame) -> Vec<String> {
    frame
        .rows
        .iter()
        .map(|row| console::strip_ansi_codes(row).into_owned())
        .collect()
}

#[test]
fn typed_values_need_neither_clone_nor_formatting_when_no_default_is_configured() {
    struct Parsed(u16);
    impl FromStr for Parsed {
        type Err = std::num::ParseIntError;
        fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
            text.parse().map(Self)
        }
    }
    let answer = simulate(
        Input::<Parsed>::new().with_initial_text("007"),
        vec![Key::Enter],
    )
    .unwrap()
    .unwrap();
    assert_eq!(answer.value.0, 7);
    assert_eq!(answer.text, "007");
}

#[test]
fn original_typed_defaults_are_validated_without_cloning_or_reparsing_their_display_text() {
    struct Original(u16);
    impl fmt::Display for Original {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("display-only")
        }
    }
    impl FromStr for Original {
        type Err = &'static str;
        fn from_str(_: &str) -> std::result::Result<Self, Self::Err> {
            panic!("a default must not be reparsed")
        }
    }
    let mut attempts = 0;
    let answer = simulate(
        Input::new()
            .default(Original(7))
            .validate_with(|value: &Original| {
                assert_eq!(value.0, 7);
                attempts += 1;
                if attempts == 1 {
                    Err("Try again")
                } else {
                    Ok(())
                }
            }),
        vec![Key::Enter, Key::Enter],
    )
    .unwrap()
    .unwrap();
    assert_eq!(attempts, 2);
    assert_eq!(answer.value.0, 7);
    assert_eq!(answer.text, "display-only");
}

#[test]
fn empty_default_and_whitespace_precedence_matches_the_documented_policy() {
    assert_eq!(
        simulate(Input::new().default("saved".to_owned()), vec![Key::Enter])
            .unwrap()
            .unwrap()
            .value,
        "saved"
    );
    assert_eq!(
        simulate(
            Input::new().default("saved".to_owned()).allow_empty(true),
            vec![Key::Enter]
        )
        .unwrap()
        .unwrap()
        .value,
        "saved"
    );
    assert_eq!(
        simulate(Input::<String>::new().allow_empty(true), vec![Key::Enter])
            .unwrap()
            .unwrap()
            .value,
        ""
    );
    assert_eq!(
        simulate(
            Input::<String>::new(),
            vec![Key::Enter, Key::Char('x'), Key::Enter]
        )
        .unwrap()
        .unwrap()
        .value,
        "x"
    );
    assert_eq!(
        simulate(
            Input::new().default("saved".to_owned()),
            vec![Key::Char(' '), Key::Char(' '), Key::Enter]
        )
        .unwrap()
        .unwrap()
        .value,
        "  "
    );
    assert_eq!(
        simulate(
            Input::<u16>::new().allow_empty(true),
            vec![Key::Enter, Key::Char('4'), Key::Char('2'), Key::Enter]
        )
        .unwrap()
        .unwrap()
        .value,
        42
    );
    assert_eq!(
        simulate(
            Input::new().default("saved".to_owned()).show_default(false),
            vec![Key::Enter]
        )
        .unwrap()
        .unwrap()
        .value,
        "saved"
    );
}

#[test]
fn validators_are_ordered_mutable_and_skipped_until_parsing_succeeds() {
    let log = RefCell::new(Vec::new());
    let input = Input::<u16>::new()
        .with_initial_text("bad")
        .validate_with(|value: &u16| {
            log.borrow_mut().push(format!("first:{value}"));
            if *value == 1 {
                Err("Too small")
            } else {
                Ok(())
            }
        })
        .validate_with(|value: &u16| {
            log.borrow_mut().push(format!("second:{value}"));
            Ok::<(), &'static str>(())
        });
    let value = simulate(
        input,
        vec![
            Key::Enter,
            Key::Backspace,
            Key::Backspace,
            Key::Backspace,
            Key::Char('1'),
            Key::Enter,
            Key::Backspace,
            Key::Char('2'),
            Key::Enter,
        ],
    )
    .unwrap()
    .unwrap()
    .value;
    assert_eq!(value, 2);
    assert_eq!(*log.borrow(), ["first:1", "first:2", "second:2"]);
}

#[test]
fn validation_retries_retain_the_draft_cursor_and_feedback_until_content_changes() {
    let mut editor = Editor::new("12x3".into());
    let mut submission = Submission::<u16> {
        default: None,
        validators: Vec::new(),
        allow_empty: false,
    };
    let mut keys = [Key::Enter, Key::ArrowLeft, Key::Backspace, Key::Escape].into_iter();
    let mut snapshots = Vec::new();
    assert!(
        drive(
            &mut editor,
            &mut submission,
            None,
            || Ok(keys.next().unwrap()),
            |editor| {
                snapshots.push((
                    editor.buffer.clone(),
                    editor.cursor,
                    editor.feedback.is_some(),
                ));
                Ok(())
            }
        )
        .unwrap()
        .is_none()
    );
    assert_eq!(
        snapshots,
        [
            ("12x3".into(), 4, false),
            ("12x3".into(), 4, true),
            ("12x3".into(), 3, true),
            ("123".into(), 2, false)
        ]
    );
}

#[test]
fn input_key_decoding_is_separate_from_selection_and_ignores_tab_and_controls() {
    for key in [
        Key::Tab,
        Key::BackTab,
        Key::Char('\t'),
        Key::Char('\0'),
        Key::ArrowUp,
        Key::ArrowDown,
    ] {
        assert_eq!(keyboard::decode_input(key), InputAction::Ignore);
    }
    assert_eq!(
        keyboard::decode_input(Key::Char(' ')),
        InputAction::Insert(' ')
    );
    assert_eq!(
        keyboard::decode_input(Key::Char('q')),
        InputAction::Insert('q')
    );
    assert_eq!(
        keyboard::decode_input(Key::Char('\u{1}')),
        InputAction::Home
    );
    assert_eq!(keyboard::decode_input(Key::Char('\u{5}')), InputAction::End);
    for key in [Key::Escape, Key::CtrlC] {
        assert!(
            simulate(Input::<String>::new(), vec![key])
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn grapheme_edits_and_neighbor_merges_never_leave_a_cursor_inside_a_cluster() {
    let mut editor = Editor::new("e\u{301}界".into());
    editor.apply(InputAction::Left);
    assert_eq!(editor.cursor, 3);
    editor.apply(InputAction::Delete);
    assert_eq!(editor.buffer, "e\u{301}");
    editor.apply(InputAction::Backspace);
    assert!(editor.buffer.is_empty());
    for c in "A👩‍👩‍👧‍👦B".chars() {
        editor.apply(InputAction::Insert(c));
    }
    editor.apply(InputAction::Left);
    editor.apply(InputAction::Backspace);
    assert_eq!(editor.buffer, "AB");
    assert_eq!(editor.cursor, 1);
    let mut editor = Editor::new("👩👩".into());
    editor.apply(InputAction::Left);
    editor.apply(InputAction::Insert('\u{200d}'));
    assert_eq!(editor.buffer, "👩‍👩");
    assert_eq!(editor.cursor, editor.buffer.len());
    editor.apply(InputAction::Backspace);
    assert_eq!(editor.buffer, "");
    let mut editor = Editor::new("🇦-🇧".into());
    editor.apply(InputAction::Left);
    editor.apply(InputAction::Backspace);
    assert_eq!(editor.buffer, "🇦🇧");
    assert_eq!(editor.cursor, editor.buffer.len());
}

#[test]
fn ghost_text_is_not_editable_and_restores_when_the_typed_buffer_becomes_empty() {
    let metadata = prompt(None);
    let layout = layout();
    let theme = MinimalTheme::new();
    let view = view::View {
        prompt: &metadata,
        layout: &layout,
        theme: &theme,
        default_text: Some("long-default"),
        show_default: true,
    };
    let mut editor = Editor::new(String::new());
    for action in [
        InputAction::Left,
        InputAction::Right,
        InputAction::Home,
        InputAction::End,
    ] {
        editor.apply(action);
    }
    let first = view.frame(&mut editor, 24, 80).unwrap();
    assert_eq!(plain(&first), ["Owner › long-default"]);
    assert_eq!(first.cursor_column, 8);
    assert!(editor.buffer.is_empty());
    assert_eq!(editor.cursor, 0);
    editor.apply(InputAction::Insert('x'));
    let second = view.frame(&mut editor, 24, 80).unwrap();
    assert_eq!(plain(&second), ["Owner › x"]);
    assert_eq!(second.cursor_column, 9);
    editor.apply(InputAction::Backspace);
    assert_eq!(
        plain(&view.frame(&mut editor, 24, 80).unwrap()),
        ["Owner › long-default"]
    );
    let answer = simulate(
        Input::new()
            .default("ghost".to_owned())
            .with_initial_text("prefill"),
        vec![Key::Enter],
    )
    .unwrap()
    .unwrap();
    assert_eq!(answer.value, "prefill");
}

#[test]
fn input_auto_and_explicit_placement_use_visible_normalized_help() {
    let theme = MinimalTheme::new();
    let mut editor = Editor::new(String::new());
    for help in [None, Some(""), Some(" \n\t"), Some("\x1b[31m\x1b[0m")] {
        let metadata = prompt(help);
        let layout = layout();
        let frame = view::View {
            prompt: &metadata,
            layout: &layout,
            theme: &theme,
            default_text: Some("saved"),
            show_default: true,
        }
        .frame(&mut editor, 24, 90)
        .unwrap();
        assert_eq!(plain(&frame), ["Owner › saved"]);
        assert_eq!(frame.cursor_row, 0);
    }
    let metadata = prompt(Some("Help text"));
    for (position, expected_row) in [
        (ContextPosition::Inline, 1),
        (ContextPosition::Above, 2),
        (ContextPosition::Below, 2),
        (ContextPosition::Footer, 1),
        (ContextPosition::Hidden, 0),
    ] {
        let layout = PromptLayout {
            help_position: position,
            ..layout()
        };
        let frame = view::View {
            prompt: &metadata,
            layout: &layout,
            theme: &theme,
            default_text: Some("saved"),
            show_default: true,
        }
        .frame(&mut editor, 24, 90)
        .unwrap();
        assert_eq!(frame.cursor_row, expected_row);
        if position == ContextPosition::Inline {
            assert_eq!(plain(&frame), ["Owner - Help text", "› saved"]);
            assert_eq!(frame.cursor_column, 2);
        }
    }
    for (position, row) in [(InputPosition::Inline, 0), (InputPosition::Below, 1)] {
        let layout = PromptLayout {
            input_position: position,
            ..layout()
        };
        let frame = view::View {
            prompt: &metadata,
            layout: &layout,
            theme: &theme,
            default_text: Some("saved"),
            show_default: true,
        }
        .frame(&mut editor, 24, 90)
        .unwrap();
        assert_eq!(frame.cursor_row, row);
    }
}

struct OddTheme(RefCell<Vec<Option<String>>>);
impl Theme for OddTheme {
    fn format_input_prompt(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        default: Option<&str>,
    ) -> fmt::Result {
        self.0.borrow_mut().push(default.map(str::to_owned));
        write!(f, "› BEFORE<{prompt}>EDIT ")
    }
}

#[test]
fn editable_origin_comes_from_the_rendered_prefix_and_ghost_defaults_are_not_theme_hints() {
    let theme = OddTheme(RefCell::new(Vec::new()));
    let metadata = prompt(Some("Help"));
    let mut editor = Editor::new(String::new());
    let config = layout();
    let view = view::View {
        prompt: &metadata,
        layout: &config,
        theme: &theme,
        default_text: Some("saved"),
        show_default: true,
    };
    let frame = view.frame(&mut editor, 24, 100).unwrap();
    assert_eq!(frame.cursor_row, 1);
    assert_eq!(frame.cursor_column, 6);
    assert_eq!(plain(&frame)[1], ">EDIT saved");
    assert!(theme.0.borrow().iter().all(Option::is_none));
    let config = PromptLayout {
        input_default_display: DefaultDisplay::Hint,
        ..layout()
    };
    view::View {
        prompt: &metadata,
        layout: &config,
        theme: &theme,
        default_text: Some("saved"),
        show_default: true,
    }
    .frame(&mut editor, 24, 100)
    .unwrap();
    assert_eq!(theme.0.borrow().last(), Some(&Some("saved".into())));
}

#[test]
fn generic_dialoguer_themes_and_multiline_hooks_preserve_layout_owned_boundaries() {
    let metadata = prompt(Some("Help"));
    let config = layout();
    let mut editor = Editor::new(String::new());
    for (theme, origin) in [
        (&dialoguer::theme::SimpleTheme as &dyn Theme, 2),
        (&dialoguer::theme::ColorfulTheme::default(), 3),
        (&MinimalTheme::new(), 2),
    ] {
        let frame = view::View {
            prompt: &metadata,
            layout: &config,
            theme,
            default_text: Some("saved"),
            show_default: true,
        }
        .frame(&mut editor, 24, 90)
        .unwrap();
        assert_eq!(frame.cursor_row, 1);
        assert_eq!(frame.cursor_column, origin);
    }
    struct Newline;
    impl Theme for Newline {
        fn format_input_prompt(
            &self,
            f: &mut dyn fmt::Write,
            prompt: &str,
            _: Option<&str>,
        ) -> fmt::Result {
            writeln!(f, "<{prompt}>")
        }
    }
    let metadata = prompt(None);
    let frame = view::View {
        prompt: &metadata,
        layout: &config,
        theme: &Newline,
        default_text: Some("saved"),
        show_default: true,
    }
    .frame(&mut editor, 24, 90)
    .unwrap();
    assert_eq!(plain(&frame), ["<Owner>", "saved"]);
    assert_eq!(frame.cursor_column, 0);
}

#[test]
fn ghost_styles_are_isolated_and_summaries_use_only_question_and_accepted_text() {
    let metadata = prompt(Some("Help text"));
    let config = PromptLayout {
        input_ghost_style: Style::new().dim().force_styling(true),
        ..layout()
    };
    let theme = MinimalTheme {
        prompt_style: Style::new().white().bold().force_styling(true),
        ..Default::default()
    };
    let view = view::View {
        prompt: &metadata,
        layout: &config,
        theme: &theme,
        default_text: Some("ghost"),
        show_default: true,
    };
    let frame = view.frame(&mut Editor::new(String::new()), 24, 80).unwrap();
    assert!(frame.rows[frame.cursor_row].contains("\x1b[m\x1b[2mghost\x1b[m"));
    let summary = view.summary("typed", true, 90).unwrap().unwrap();
    assert_eq!(
        summary
            .iter()
            .map(|row| console::strip_ansi_codes(row).into_owned())
            .collect::<String>(),
        "Owner · typed"
    );
    struct NoSummary;
    impl Theme for NoSummary {
        fn format_input_prompt_selection(
            &self,
            _: &mut dyn fmt::Write,
            _: &str,
            _: &str,
        ) -> fmt::Result {
            panic!("report(false) must skip summary formatting")
        }
    }
    let view = view::View {
        theme: &NoSummary,
        ..view
    };
    assert!(view.summary("typed", false, 90).unwrap().is_none());
}

#[test]
fn unicode_cursor_columns_horizontal_scrolling_and_resize_never_change_returned_text() {
    let metadata = PromptMetadata {
        question: "Owner 界".into(),
        help: None,
    };
    let config = layout();
    let theme = MinimalTheme::new();
    let view = view::View {
        prompt: &metadata,
        layout: &config,
        theme: &theme,
        default_text: None,
        show_default: true,
    };
    let mut editor = Editor::new("e\u{301}界".into());
    let frame = view.frame(&mut editor, 24, 90).unwrap();
    assert_eq!(
        frame.cursor_column,
        console::measure_text_width("Owner 界 › ") + 3
    );
    let text = "界❤️👩‍👩‍👧‍👦e\u{301}".repeat(12);
    let mut editor = Editor::new(text.clone());
    for width in [20, 50, 12, 90] {
        let frame = view.frame(&mut editor, 24, width).unwrap();
        assert!(frame.cursor_column < width);
        assert!(
            frame
                .rows
                .iter()
                .all(|row| console::measure_text_width(row) < width)
        );
        assert!(
            editor
                .buffer
                .grapheme_indices(true)
                .map(|(index, _)| index)
                .chain(std::iter::once(editor.buffer.len()))
                .any(|index| index == editor.view_start)
        );
    }
    editor.apply(InputAction::Home);
    view.frame(&mut editor, 24, 20).unwrap();
    assert_eq!(editor.view_start, 0);
    let answer = simulate(
        Input::<String>::new().with_initial_text(text.clone()),
        vec![Key::Enter],
    )
    .unwrap()
    .unwrap();
    assert_eq!(answer.value, text);
}

#[test]
fn tiny_input_frames_keep_the_cursor_in_bounds_with_long_defaults_and_context() {
    let metadata = prompt(Some("Long help 界 👩‍👩‍👧‍👦"));
    let theme = MinimalTheme::new();
    for position in [
        InputPosition::Auto,
        InputPosition::Inline,
        InputPosition::Below,
    ] {
        let config = PromptLayout {
            input_position: position,
            ..layout()
        };
        let view = view::View {
            prompt: &metadata,
            layout: &config,
            theme: &theme,
            default_text: Some("a very long ghost default 界❤️"),
            show_default: true,
        };
        for rows in 1..8 {
            for cols in 1..40 {
                let frame = view
                    .frame(&mut Editor::new(String::new()), rows, cols)
                    .unwrap();
                assert!(frame.rows.len() <= rows.saturating_sub(1).max(1));
                assert!(frame.cursor_row < frame.rows.len());
                assert!(frame.cursor_column < cols);
                assert!(
                    frame
                        .rows
                        .iter()
                        .all(|row| console::measure_text_width(row) < cols)
                );
            }
        }
    }
}

fn fake_frame(rows: &[&str], cursor: (usize, usize)) -> view::InputFrame {
    view::InputFrame {
        rows: rows.iter().map(|row| (*row).into()).collect(),
        cursor_row: cursor.0,
        cursor_column: cursor.1,
    }
}

#[test]
fn input_session_clears_from_the_cursor_to_the_heading_origin_including_footer_rows() {
    let events = RefCell::new(Vec::new());
    {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            Ok(())
        });
        session
            .draw(&fake_frame(
                &["heading", "› long ghost", "validation", "footer"],
                (1, 2),
            ))
            .unwrap();
        events.borrow_mut().clear();
        session
            .draw(&fake_frame(&["› x", "footer"], (0, 3)))
            .unwrap();
        let snapshot = events.borrow();
        assert_eq!(&snapshot[..5], ["Hide", "Flush", "Up(1)", "Home", "Clear"]);
        assert!(snapshot.iter().any(|event| event == "Right(3)"));
        drop(snapshot);
        session.finish(None).unwrap();
    }
    assert_eq!(events.borrow().last().unwrap(), "Flush");
    assert!(events.borrow().iter().any(|event| event == "Show"));
}

#[test]
fn partial_frame_write_failures_clear_only_rows_that_were_reached() {
    let events = RefCell::new(Vec::new());
    let writes = Cell::new(0);
    {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            if matches!(operation, session::Operation::Write(_)) {
                writes.set(writes.get() + 1);
                if writes.get() == 2 {
                    return Err(std::io::Error::other("write failed").into());
                }
            }
            Ok(())
        });
        let error = session
            .draw(&fake_frame(
                &["heading", "› partial", "unwritten footer"],
                (1, 2),
            ))
            .unwrap_err();
        assert!(error.to_string().contains("write failed"));
        events.borrow_mut().clear();
    }
    let events = events.into_inner();
    assert_eq!(
        events,
        ["Reset", "Flush", "Up(1)", "Home", "Clear", "Show", "Flush"]
    );
}

#[test]
fn session_cleanup_errors_preserve_the_original_read_failure_and_restore_visibility() {
    let events = RefCell::new(Vec::new());
    let reading = Cell::new(false);
    let error = {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            if reading.get() && matches!(operation, session::Operation::Clear) {
                return Err(std::io::Error::other("clear failed").into());
            }
            Ok(())
        });
        let mut editor = Editor::new(String::new());
        let mut submission = Submission::<String> {
            default: None,
            validators: Vec::new(),
            allow_empty: false,
        };
        drive(
            &mut editor,
            &mut submission,
            None,
            || {
                reading.set(true);
                Err(std::io::Error::other("read failed").into())
            },
            |_| session.draw(&fake_frame(&["› input", "footer"], (0, 2))),
        )
    }
    .err()
    .unwrap();
    assert!(error.to_string().contains("read failed"));
    assert_eq!(events.borrow().last().unwrap(), "Flush");
    assert_eq!(events.borrow()[events.borrow().len() - 2], "Show");
}

#[test]
fn cursor_visibility_and_owned_rows_are_restored_during_unwinding() {
    let events = RefCell::new(Vec::new());
    let panic_once = Cell::new(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            if matches!(operation, session::Operation::Write(_)) && panic_once.replace(false) {
                panic!("injected failure");
            }
            Ok(())
        });
        session.draw(&fake_frame(&["› input"], (0, 2))).unwrap();
    }));
    assert!(result.is_err());
    let events = events.into_inner();
    assert_eq!(
        &events[events.len() - 7..],
        ["Reset", "Flush", "Up(0)", "Home", "Clear", "Show", "Flush"]
    );
}

#[test]
fn completed_summaries_survive_session_drop_without_help_or_ghost_suffixes() {
    let events = RefCell::new(Vec::new());
    {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            Ok(())
        });
        session
            .draw(&fake_frame(&["heading help", "› typed", "footer"], (1, 7)))
            .unwrap();
        session.finish(Some(&["Owner · typed".into()])).unwrap();
        events.borrow_mut().clear();
    }
    assert_eq!(*events.borrow(), ["Reset", "Show", "Flush"]);
}

#[test]
fn validation_rows_do_not_move_the_editable_origin_or_leave_unsanitized_error_content() {
    let metadata = prompt(Some("Context below the editor"));
    let config = PromptLayout {
        help_position: ContextPosition::Footer,
        ..layout()
    };
    let theme = MinimalTheme::new();
    let view = view::View {
        prompt: &metadata,
        layout: &config,
        theme: &theme,
        default_text: None,
        show_default: true,
    };
    let mut editor = Editor::new("bad".into());
    let before = view.frame(&mut editor, 24, 40).unwrap();
    editor.feedback = Some("\x1b[2JUse a valid value\nthen press Enter".into());
    let after = view.frame(&mut editor, 24, 40).unwrap();
    assert_eq!(
        (before.cursor_row, before.cursor_column),
        (after.cursor_row, after.cursor_column)
    );
    assert!(after.rows.len() > before.rows.len());
    assert!(
        !after
            .rows
            .iter()
            .any(|row| row.contains("\x1b[2J") || row.contains('\n'))
    );
    editor.apply(InputAction::Backspace);
    let corrected = view.frame(&mut editor, 24, 40).unwrap();
    assert_eq!(corrected.rows.len(), before.rows.len());
}

#[test]
fn flush_and_theme_errors_cleanup_the_previous_frame_and_keep_the_cursor_visible() {
    let events = RefCell::new(Vec::new());
    let flush_once = Cell::new(true);
    {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            if matches!(operation, session::Operation::Flush) && flush_once.replace(false) {
                return Err(std::io::Error::other("flush failed").into());
            }
            Ok(())
        });
        assert!(
            session
                .draw(&fake_frame(&["› input"], (0, 2)))
                .unwrap_err()
                .to_string()
                .contains("flush failed")
        );
    }
    assert_eq!(events.borrow()[events.borrow().len() - 2], "Show");
    struct Broken;
    impl Theme for Broken {
        fn format_input_prompt(
            &self,
            _: &mut dyn fmt::Write,
            _: &str,
            _: Option<&str>,
        ) -> fmt::Result {
            Err(fmt::Error)
        }
    }
    let error = {
        let mut session = session::Session::new(|operation| {
            events.borrow_mut().push(format!("{operation:?}"));
            Ok(())
        });
        session
            .draw(&fake_frame(&["heading", "› input", "footer"], (1, 2)))
            .unwrap();
        let metadata = prompt(None);
        let config = layout();
        view::View {
            prompt: &metadata,
            layout: &config,
            theme: &Broken,
            default_text: None,
            show_default: true,
        }
        .frame(&mut Editor::new(String::new()), 24, 80)
        .unwrap_err()
    };
    assert!(matches!(error, Error::Theme(_)));
    assert_eq!(events.borrow()[events.borrow().len() - 2], "Show");
}

#[test]
fn initial_text_is_editable_single_line_content_and_literal_spaces_are_preserved() {
    let value = simulate(
        Input::<String>::new().with_initial_text("\x1b[31m a\nb\t\x1b[0m"),
        vec![Key::Enter],
    )
    .unwrap()
    .unwrap()
    .value;
    assert_eq!(value, " a b ");
    let metadata = prompt(None);
    let config = layout();
    let theme = MinimalTheme::new();
    let view = view::View {
        prompt: &metadata,
        layout: &config,
        theme: &theme,
        default_text: Some("ghost"),
        show_default: false,
    };
    let frame = view.frame(&mut Editor::new(String::new()), 24, 80).unwrap();
    assert_eq!(plain(&frame), ["Owner › "]);
}

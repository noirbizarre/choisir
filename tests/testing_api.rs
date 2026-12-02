#![cfg(feature = "testing")]

use choisir::{
    Confirm, ContextPosition, CounterPosition, DefaultDisplay, Error, Input, InputPosition,
    MultiSelect, PromptLayout, SearchMode, Select, SelectItem,
    testing::{
        Dimensions, Key, OperationKind, OutputOperation, PromptKind, PromptTranscript,
        ScriptSession, ScriptStep,
    },
    theme::{DisplayRole, MinimalTheme, ThemeDecorator},
};
use std::{
    cell::Cell,
    fmt, io,
    panic::{AssertUnwindSafe, catch_unwind},
    str::FromStr,
};

struct Token(u8);

#[test]
fn grouped_checkboxes_show_linked_children_and_return_only_original_leaf_values() {
    use choisir::MultiSelectItem;
    let mut session = ScriptSession::new([
        Key::Char('e'),
        Key::Char('m'),
        Key::Char('a'),
        Key::Char('i'),
        Key::Char('l'),
        Key::Char(' '),
        Key::Escape,
        Key::ArrowDown,
        Key::Char(' '),
        Key::Enter,
    ]);
    let values = MultiSelect::new()
        .choice(MultiSelectItem::section(
            "User",
            [
                SelectItem::new(Token(1), "Email"),
                SelectItem::new(Token(2), "Name"),
            ],
        ))
        .search(SearchMode::Typeahead)
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(
        values.into_iter().map(|value| value.0).collect::<Vec<_>>(),
        [2]
    );
    let transcript = session.transcript();
    assert!(has_text(&transcript[0], "✔ Email"));
    assert!(has_text(&transcript[0], "✔ Name"));
    assert!(has_text(&transcript[0], "◩ User"));
    let summary = transcript[0]
        .operations()
        .iter()
        .filter_map(|record| {
            if let OutputOperation::WriteLine(text) = record.operation() {
                Some(text)
            } else {
                None
            }
        })
        .next_back()
        .unwrap();
    assert!(console::strip_ansi_codes(summary).contains("Name"));
    assert!(!console::strip_ansi_codes(summary).contains("User"));
    session.assert_finished().unwrap();
}

fn shown(transcript: &PromptTranscript) -> bool {
    transcript.operations().iter().any(|record| {
        matches!(record.operation(), OutputOperation::Show) && record.result().is_ok()
    })
}
fn cleared(transcript: &PromptTranscript, height: usize) -> bool {
    transcript.operations().iter().any(|record| {
        matches!(record.operation(), OutputOperation::ClearLastLines(rows) if *rows == height)
            && record.result().is_ok()
    })
}
fn has_text(transcript: &PromptTranscript, text: &str) -> bool {
    transcript
        .frames()
        .iter()
        .any(|frame| frame.plain_rows().join("\n").contains(text))
}

#[test]
fn owned_shortcuts_survive_omission_reordering_and_leave_events_for_the_next_prompt() {
    let definitions = [
        (true, SelectItem::new(Token(7), "Same").shortcut('s')),
        (false, SelectItem::new(Token(8), "Same").shortcut('a')),
        (
            true,
            SelectItem::new(Token(9), "Same")
                .with_description("Diff")
                .shortcut('d'),
        ),
    ]
    .into_iter()
    .rev()
    .filter_map(|(available, item)| available.then_some(item));
    let mut session = ScriptSession::new([Key::Char('a'), Key::Char('D'), Key::Enter]);
    let value = Select::new()
        .choices(definitions)
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(value.0, 9);
    assert_eq!(session.remaining_steps(), 1);
    assert!(matches!(
        session.assert_finished(),
        Err(Error::ScriptStepsRemaining { remaining: 1 })
    ));
    let first = session.transcript();
    assert_eq!(first[0].kind(), PromptKind::Select);
    assert!(has_text(&first[0], "D/S choose"));
    assert!(shown(&first[0]));
    let last_write = first[0]
        .operations()
        .iter()
        .rposition(|record| matches!(record.operation(), OutputOperation::WriteLine(_)))
        .unwrap();
    assert!(!first[0].operations()[last_write + 1..].iter().any(
        |record| matches!(record.operation(), OutputOperation::ClearLastLines(rows) if *rows > 0)
    ));
    let answer: String = Input::new()
        .default("original".to_owned())
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(answer, "original");
    session.assert_finished().unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(session.transcript().len(), 2);
    assert_eq!(session.transcript()[1].kind(), PromptKind::Input);
}

#[test]
fn finite_exhaustion_errors_after_ignored_or_rejected_actions_without_synthesizing_acceptance() {
    for keys in [
        vec![],
        vec![Key::Tab],
        vec![Key::Enter],
        vec![Key::Escape],
        vec![Key::Char('q')],
    ] {
        let mut session = ScriptSession::new(keys);
        assert!(matches!(
            Confirm::new().interact_with_session(&mut session),
            Err(Error::ScriptExhausted)
        ));
        assert!(shown(&session.transcript()[0]));
        session.assert_finished().unwrap();
    }
    let mut session = ScriptSession::new([Key::Char('z'), Key::Enter]);
    assert!(matches!(
        Select::new()
            .item(Token(1), "Alpha")
            .search(SearchMode::Typeahead)
            .interact_with_session_opt(&mut session),
        Err(Error::ScriptExhausted)
    ));
    assert!(has_text(&session.transcript()[0], "No matching options"));
    let mut session = ScriptSession::new([Key::Enter]);
    let error = Input::<String>::new()
        .interact_with_session_opt(&mut session)
        .unwrap_err();
    assert!(matches!(error, Error::ScriptExhausted));
    assert_eq!(
        miette::Diagnostic::code(&error).unwrap().to_string(),
        "choisir::testing::exhausted"
    );
    assert!(has_text(&session.transcript()[0], "Enter a value"));
}

#[test]
fn strict_and_optional_cancellation_use_each_widgets_actual_key_policy() {
    let mut session = ScriptSession::new([Key::Escape, Key::Char('Q'), Key::Enter]);
    assert!(
        !Confirm::new()
            .default(false)
            .interact_with_session(&mut session)
            .unwrap()
    );
    session.assert_finished().unwrap();
    for key in [Key::Escape, Key::Char('q'), Key::CtrlC] {
        let mut session = ScriptSession::new([key]);
        assert_eq!(
            Confirm::new()
                .interact_with_session_opt(&mut session)
                .unwrap(),
            None
        );
    }
    let mut session = ScriptSession::new([Key::Char('y'), Key::ArrowRight, Key::Enter]);
    assert!(
        !Confirm::new()
            .default(false)
            .show_default(false)
            .wait_for_newline(true)
            .interact_with_session(&mut session)
            .unwrap()
    );
    let mut session = ScriptSession::new([Key::CtrlC]);
    assert!(matches!(
        Confirm::new().interact_with_session(&mut session),
        Err(Error::Cancelled)
    ));
    for key in [Key::Escape, Key::CtrlC] {
        let mut session = ScriptSession::new([key]);
        assert!(
            Select::new()
                .item(Token(1), "One")
                .interact_with_session_opt(&mut session)
                .unwrap()
                .is_none()
        );
    }
    let mut session = ScriptSession::new([Key::Char('z'), Key::Escape, Key::Escape]);
    assert!(
        MultiSelect::new()
            .item(Token(1), "One")
            .search(SearchMode::Typeahead)
            .interact_with_session_opt(&mut session)
            .unwrap()
            .is_none()
    );
    let mut session = ScriptSession::new([Key::Escape]);
    assert!(matches!(
        Input::<String>::new()
            .with_initial_text("draft")
            .interact_with_session(&mut session),
        Err(Error::Cancelled)
    ));
    let mut session = ScriptSession::new([Key::CtrlC]);
    assert_eq!(
        Input::<u16>::new()
            .interact_with_session_opt(&mut session)
            .unwrap(),
        None
    );
}

#[test]
fn original_typed_defaults_and_borrowed_validators_survive_feedback_and_consecutive_resizes() {
    struct Original(u8);
    impl fmt::Display for Original {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("not parseable")
        }
    }
    impl FromStr for Original {
        type Err = &'static str;
        fn from_str(_: &str) -> Result<Self, Self::Err> {
            panic!("default must not be reparsed")
        }
    }
    for mode in [DefaultDisplay::Ghost, DefaultDisplay::Hint] {
        let attempts = Cell::new(0);
        let display = |role, text: &str| {
            if role == DisplayRole::DefaultPreview {
                "short".into()
            } else {
                text.to_owned()
            }
        };
        let mut session = ScriptSession::from_steps([
            Key::Enter.into(),
            ScriptStep::Resize(Dimensions::new(12, 40).unwrap()),
            ScriptStep::Resize(Dimensions::new(10, 45).unwrap()),
            Key::Enter.into(),
        ]);
        let result = Input::new()
            .with_prompt("Value")
            .with_help("Context")
            .default(Original(7))
            .display_text(&display)
            .layout(PromptLayout {
                input_position: InputPosition::Below,
                input_default_display: mode,
                ..Default::default()
            })
            .validate_with(|value: &Original| {
                assert_eq!(value.0, 7);
                attempts.set(attempts.get() + 1);
                if attempts.get() == 1 {
                    Err("Retry original")
                } else {
                    Ok(())
                }
            })
            .interact_with_session(&mut session)
            .unwrap();
        assert_eq!(result.0, 7);
        assert_eq!(attempts.get(), 2);
        let transcript = session.transcript();
        let frames = transcript[0].frames();
        assert_eq!(frames.len(), 4);
        assert_eq!(frames[0].dimensions(), Dimensions::new(24, 80).unwrap());
        assert_eq!(frames[2].dimensions(), Dimensions::new(12, 40).unwrap());
        assert_eq!(frames[3].dimensions(), Dimensions::new(10, 45).unwrap());
        for frame in &frames[1..] {
            assert!(frame.plain_rows().join("\n").contains("Retry original"));
        }
        assert!(frames.iter().all(|frame| frame.cursor().is_some()));
        assert!(frames[0].plain_rows().join("\n").contains("short"));
        session.assert_finished().unwrap();
    }
}

#[test]
fn scripted_editing_and_validation_retries_share_the_grapheme_editor_and_submission_order() {
    let mut session = ScriptSession::new([
        Key::Home,
        Key::ArrowRight,
        Key::Del,
        Key::End,
        Key::Backspace,
        Key::Enter,
    ]);
    let value = Input::new()
        .with_initial_text("a👩‍👩‍👧‍👦e\u{301}界")
        .min_length(2)
        .max_length(2)
        .counter(CounterPosition::Footer)
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(value, "ae\u{301}");
    struct Parsed(u16);
    impl FromStr for Parsed {
        type Err = std::num::ParseIntError;
        fn from_str(text: &str) -> Result<Self, Self::Err> {
            text.parse().map(Self)
        }
    }
    let mut session = ScriptSession::new([Key::Enter]);
    assert_eq!(
        Input::<Parsed>::new()
            .with_initial_text("007")
            .interact_with_session(&mut session)
            .unwrap()
            .0,
        7
    );
    let calls = Cell::new(0);
    let mut session = ScriptSession::from_steps([
        Key::Enter.into(),
        Key::Backspace.into(),
        Key::Backspace.into(),
        Key::Backspace.into(),
        Key::Char('9').into(),
        Key::Enter.into(),
        Key::Backspace.into(),
        Key::Char('1').into(),
        Key::Char('2').into(),
        Key::Enter.into(),
        ScriptStep::Resize(Dimensions::new(10, 30).unwrap()),
        Key::Enter.into(),
    ]);
    let value = Input::<u16>::new()
        .with_initial_text("bad")
        .min_value(10)
        .max_value(20)
        .validate_with(|_: &u16| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                Err("Retry parsed")
            } else {
                Ok(())
            }
        })
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(value, 12);
    assert_eq!(calls.get(), 2);
    assert!(has_text(
        &session.transcript()[0],
        "Value must be at least 10"
    ));
    assert!(has_text(&session.transcript()[0], "Retry parsed"));
}

#[test]
fn multi_selection_keeps_hidden_checks_and_global_inversion_through_validation_retries() {
    let mut session = ScriptSession::new([
        Key::Enter,
        Key::Char('b'),
        Key::Char(' '),
        Key::Home,
        Key::Enter,
        Key::Home,
        Key::Escape,
        Key::Enter,
    ]);
    let values = MultiSelect::new()
        .item(Token(7), "Alpha")
        .item(Token(9), "Beta")
        .item(Token(11), "Gamma")
        .defaults(&[0])
        .min(2)
        .max(3)
        .search(SearchMode::Typeahead)
        .counter(CounterPosition::Footer)
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(
        values.into_iter().map(|value| value.0).collect::<Vec<_>>(),
        [7, 9]
    );
    assert!(has_text(&session.transcript()[0], "Select at least 2"));
    session.assert_finished().unwrap();
}

#[test]
fn resize_updates_page_geometry_and_persists_across_prompts_without_changing_owned_snapshots() {
    let mut session = ScriptSession::from_steps([
        ScriptStep::Resize(Dimensions::new(4, 12).unwrap()),
        Key::PageDown.into(),
        Key::Enter.into(),
        Key::Enter.into(),
    ]);
    let value = Select::new()
        .items([(0, "one"), (1, "two"), (2, "three")])
        .inline()
        .page_navigation(true)
        .layout(PromptLayout {
            keybindings_position: ContextPosition::Hidden,
            ..Default::default()
        })
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(value, 2);
    let snapshot = session.transcript();
    assert_eq!(
        snapshot[0].frames()[0].dimensions(),
        Dimensions::new(24, 80).unwrap()
    );
    assert_eq!(
        snapshot[0].frames()[1].dimensions(),
        Dimensions::new(4, 12).unwrap()
    );
    let input: String = Input::new()
        .default("saved".into())
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(input, "saved");
    assert_eq!(session.dimensions(), Dimensions::new(4, 12).unwrap());
    assert_eq!(snapshot.len(), 1);
    assert_eq!(session.transcript().len(), 2);
    let transcripts = session.transcript();
    let frame = &transcripts[1].frames()[0];
    assert_eq!(frame.dimensions(), session.dimensions());
    assert!(frame.cursor().unwrap().column() < 12);
    session.assert_finished().unwrap();
}

#[test]
fn invalid_configuration_records_an_empty_attempt_without_consuming_events_or_emitting_operations()
{
    assert!(matches!(
        Dimensions::new(0, 80),
        Err(Error::ScriptConfiguration(_))
    ));
    assert!(ScriptSession::new([]).with_dimensions(24, 0).is_err());
    let mut session = ScriptSession::new([Key::Enter]);
    assert!(matches!(
        Input::new()
            .min_length(4)
            .max_length(3)
            .interact_with_session(&mut session),
        Err(Error::InputConfiguration(_))
    ));
    assert_eq!(session.remaining_steps(), 1);
    let transcript = session.transcript();
    assert_eq!(transcript.len(), 1);
    assert!(transcript[0].frames().is_empty() && transcript[0].operations().is_empty());
    let mut session = ScriptSession::new([Key::Enter]);
    assert!(matches!(
        Select::new()
            .item_with_shortcut(Token(1), "One", ' ')
            .interact_with_session(&mut session),
        Err(Error::Configuration(_))
    ));
    assert_eq!(session.remaining_steps(), 1);
    assert!(session.transcript()[0].operations().is_empty());
}

#[test]
fn failed_draws_capture_attempts_but_never_commit_frames_or_consume_keys() {
    for kind in [OperationKind::WriteLine, OperationKind::Flush] {
        let mut session = ScriptSession::new([Key::Enter]);
        // The second explicit selection flush is after writing but before publishing the frame.
        session
            .fail_operation(
                kind,
                if kind == OperationKind::Flush { 2 } else { 1 },
                io::Error::other("draw failed"),
            )
            .unwrap();
        assert!(matches!(
            Select::new()
                .item(Token(1), "One")
                .interact_with_session(&mut session),
            Err(Error::Io(_))
        ));
        let transcript = session.transcript();
        assert!(transcript[0].frames().is_empty());
        assert!(
            transcript[0]
                .operations()
                .iter()
                .any(|record| record.result().is_err() && record.operation().kind() == kind)
        );
        assert!(shown(&transcript[0]));
        assert_eq!(session.remaining_steps(), 1);
    }
    let mut session = ScriptSession::new([Key::Enter]);
    session
        .fail_operation(
            OperationKind::Flush,
            2,
            io::Error::other("input final flush"),
        )
        .unwrap();
    assert!(matches!(
        Input::<String>::new()
            .layout(PromptLayout {
                keybindings_position: ContextPosition::Hidden,
                ..Default::default()
            })
            .interact_with_session(&mut session),
        Err(Error::Io(_))
    ));
    assert!(session.transcript()[0].frames().is_empty());
    assert!(shown(&session.transcript()[0]));
}

#[test]
fn read_errors_keep_precedence_over_cleanup_failures_and_failed_restoration_is_observable() {
    let mut session =
        ScriptSession::from_steps([ScriptStep::ReadError(io::Error::other("primary read"))]);
    session
        .fail_operation(
            OperationKind::ClearLastLines,
            2,
            io::Error::other("secondary cleanup"),
        )
        .unwrap();
    let error = Select::new()
        .item(1, "One")
        .interact_with_session(&mut session)
        .unwrap_err();
    assert!(error.to_string().contains("primary read"));
    let transcript = session.transcript();
    assert!(transcript[0].operations().iter().any(|record| {
        record
            .result()
            .is_err_and(|error| error.message() == "secondary cleanup")
    }));
    assert!(cleared(
        &transcript[0],
        transcript[0].frames()[0].rows().len()
    ));
    assert!(shown(&transcript[0]));
    let mut session = ScriptSession::new([Key::Enter]);
    session
        .fail_operation(
            OperationKind::ClearLastLines,
            2,
            io::Error::other("cleanup only"),
        )
        .unwrap();
    assert!(
        Select::new()
            .item(1, "One")
            .interact_with_session(&mut session)
            .unwrap_err()
            .to_string()
            .contains("cleanup only")
    );
    let mut session = ScriptSession::new([Key::Enter]);
    session
        .fail_operation(
            OperationKind::Show,
            1,
            io::Error::new(io::ErrorKind::BrokenPipe, "restore failed"),
        )
        .unwrap();
    assert_eq!(
        Select::new()
            .item(1, "One")
            .report(false)
            .interact_with_session(&mut session)
            .unwrap(),
        1
    );
    let transcript = session.transcript();
    assert!(!shown(&transcript[0]));
    assert!(transcript[0].operations().iter().any(|record| {
        record
            .result()
            .is_err_and(|error| error.kind() == io::ErrorKind::BrokenPipe)
    }));
}

#[test]
fn failure_occurrences_are_one_shot_relative_to_registration_and_span_prompt_cleanup() {
    let mut session = ScriptSession::new([Key::Enter, Key::Enter]);
    assert!(
        session
            .fail_operation(OperationKind::WriteLine, 0, io::Error::other("zero"))
            .is_err()
    );
    session
        .fail_operation(
            OperationKind::WriteLine,
            2,
            io::Error::other("second frame"),
        )
        .unwrap();
    assert!(
        session
            .fail_operation(OperationKind::WriteLine, 2, io::Error::other("duplicate"))
            .is_err()
    );
    assert_eq!(
        Select::new()
            .item(1, "One")
            .report(false)
            .interact_with_session(&mut session)
            .unwrap(),
        1
    );
    assert!(
        session
            .fail_operation(
                OperationKind::WriteLine,
                1,
                io::Error::other("same absolute target")
            )
            .is_err()
    );
    assert!(
        session
            .fail_operation(
                OperationKind::WriteLine,
                usize::MAX,
                io::Error::other("overflow")
            )
            .is_err()
    );
    assert!(matches!(
        Select::new()
            .item(2, "Two")
            .report(false)
            .interact_with_session(&mut session),
        Err(Error::Io(_))
    ));
    assert_eq!(session.remaining_steps(), 1);
    assert_eq!(
        Select::new()
            .item(3, "Three")
            .report(false)
            .interact_with_session(&mut session)
            .unwrap(),
        3
    );
    assert_eq!(session.transcript().len(), 3);
    session.assert_finished().unwrap();
    let mut session = ScriptSession::new([Key::Enter, Key::Enter]);
    // Each selection restores Show during Drop, and those attempts count across prompt boundaries too.
    session
        .fail_operation(OperationKind::Show, 2, io::Error::other("second cleanup"))
        .unwrap();
    Select::new()
        .item(1, "One")
        .interact_with_session(&mut session)
        .unwrap();
    Select::new()
        .item(2, "Two")
        .interact_with_session(&mut session)
        .unwrap();
    assert!(shown(&session.transcript()[0]));
    assert!(!shown(&session.transcript()[1]));

    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    #[derive(Debug)]
    struct CountFormatting(Arc<AtomicUsize>);
    impl fmt::Display for CountFormatting {
        fn fmt(&self, writer: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.0.fetch_add(1, Ordering::Relaxed);
            writer.write_str("cached cleanup error")
        }
    }
    impl std::error::Error for CountFormatting {}
    let formats = Arc::new(AtomicUsize::new(0));
    let mut session = ScriptSession::new([Key::Enter]);
    session
        .fail_operation(
            OperationKind::Show,
            1,
            io::Error::other(CountFormatting(formats.clone())),
        )
        .unwrap();
    assert_eq!(formats.load(Ordering::Relaxed), 1);
    Select::new()
        .item(1, "One")
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(formats.load(Ordering::Relaxed), 1);
}

#[test]
fn initial_and_summary_theme_errors_follow_the_actual_widget_cleanup_paths() {
    let base = MinimalTheme::new();
    let initial = ThemeDecorator::new(&base)
        .on_select_prompt(|_, _, _| Err(fmt::Error))
        .on_input_prompt(|_, _, _, _| Err(fmt::Error));
    let mut session = ScriptSession::new([Key::Enter]);
    assert!(matches!(
        Select::new()
            .with_theme(&initial)
            .item(1, "One")
            .interact_with_session(&mut session),
        Err(Error::Theme(_))
    ));
    assert!(session.transcript()[0].frames().is_empty());
    assert!(shown(&session.transcript()[0]));
    assert_eq!(session.remaining_steps(), 1);
    assert!(matches!(
        Input::<String>::with_theme(&initial).interact_with_session(&mut session),
        Err(Error::Theme(_))
    ));
    assert!(session.transcript()[1].frames().is_empty());
    assert!(shown(&session.transcript()[1]));
    assert_eq!(session.remaining_steps(), 1);

    for panic in [false, true] {
        let theme = ThemeDecorator::new(&base)
            .on_select_selection(|_, _, _, _| {
                assert!(!panic, "selection summary panic");
                Err(fmt::Error)
            })
            .on_input_selection(|_, _, _, _| {
                assert!(!panic, "input summary panic");
                Err(fmt::Error)
            });
        let mut session = ScriptSession::new([Key::Enter, Key::Enter]);
        let selection = catch_unwind(AssertUnwindSafe(|| {
            Select::new()
                .with_theme(&theme)
                .item(1, "One")
                .interact_with_session(&mut session)
        }));
        if panic {
            assert!(selection.is_err());
        } else {
            assert!(matches!(selection.unwrap(), Err(Error::Theme(_))));
        }
        let input = catch_unwind(AssertUnwindSafe(|| {
            Input::with_theme(&theme)
                .default("saved".to_owned())
                .interact_with_session(&mut session)
        }));
        if panic {
            assert!(input.is_err());
        } else {
            assert!(matches!(input.unwrap(), Err(Error::Theme(_))));
        }
        let transcript = session.transcript();
        assert!(cleared(
            &transcript[0],
            transcript[0].frames()[0].rows().len()
        ));
        for prompt in &transcript {
            assert_eq!(prompt.frames().len(), 1);
            assert!(shown(prompt));
        }
        session.assert_finished().unwrap();
    }
}

#[test]
fn actual_theme_failures_and_panics_clean_up_the_last_owned_frame_before_reuse() {
    for panic in [false, true] {
        let base = MinimalTheme::new();
        let calls = Cell::new(0);
        let theme = ThemeDecorator::new(&base).on_select_prompt(|base, writer, question| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                if panic {
                    panic!("theme unwind")
                }
                return Err(fmt::Error);
            }
            base.format_select_prompt(writer, question)
        });
        let mut session = ScriptSession::new([Key::ArrowDown, Key::Enter]);
        let result = catch_unwind(AssertUnwindSafe(|| {
            Select::new()
                .with_theme(&theme)
                .items([(1, "One"), (2, "Two")])
                .interact_with_session(&mut session)
        }));
        if panic {
            assert!(result.is_err());
        } else {
            assert!(matches!(result.unwrap(), Err(Error::Theme(_))));
        }
        let transcript = session.transcript();
        assert_eq!(transcript[0].frames().len(), 1);
        assert!(cleared(
            &transcript[0],
            transcript[0].frames()[0].rows().len()
        ));
        assert!(shown(&transcript[0]));
        assert_eq!(session.remaining_steps(), 1);
        assert!(
            !Confirm::new()
                .default(false)
                .interact_with_session(&mut session)
                .unwrap()
        );
        session.assert_finished().unwrap();
    }
    let base = MinimalTheme::new();
    let calls = Cell::new(0);
    let theme = ThemeDecorator::new(&base).on_input_prompt(|base, writer, question, default| {
        calls.set(calls.get() + 1);
        assert!(calls.get() != 2, "input theme unwind");
        base.format_input_prompt(writer, question, default)
    });
    let mut session = ScriptSession::new([Key::Char('x')]);
    assert!(
        catch_unwind(AssertUnwindSafe(
            || Input::<String>::with_theme(&theme).interact_with_session(&mut session)
        ))
        .is_err()
    );
    let transcript = session.transcript();
    assert_eq!(transcript[0].frames().len(), 1);
    assert!(shown(&transcript[0]));
    assert!(
        transcript[0]
            .operations()
            .iter()
            .any(|record| matches!(record.operation(), OutputOperation::Reset))
    );
}

#[test]
fn all_report_disabled_widgets_skip_real_summary_hooks_and_completed_summaries_survive_drop() {
    let base = MinimalTheme::new();
    let theme = ThemeDecorator::new(&base)
        .on_select_selection(|_, _, _, _| panic!("unused select summary"))
        .on_multi_select_selection(|_, _, _, _| panic!("unused multi summary"))
        .on_input_selection(|_, _, _, _| panic!("unused input summary"))
        .on_confirm_selection(|_, _, _, _| panic!("unused confirm summary"));
    let mut session = ScriptSession::new([
        Key::Enter,
        Key::Char(' '),
        Key::Enter,
        Key::Char('x'),
        Key::Enter,
        Key::Char('y'),
    ]);
    assert_eq!(
        Select::new()
            .with_theme(&theme)
            .item(Token(1), "One")
            .report(false)
            .interact_with_session(&mut session)
            .unwrap()
            .0,
        1
    );
    assert_eq!(
        MultiSelect::new()
            .with_theme(&theme)
            .item(Token(2), "Two")
            .report(false)
            .interact_with_session(&mut session)
            .unwrap()[0]
            .0,
        2
    );
    assert_eq!(
        Input::<String>::with_theme(&theme)
            .report(false)
            .interact_with_session(&mut session)
            .unwrap(),
        "x"
    );
    assert!(
        Confirm::with_theme(&theme)
            .report(false)
            .interact_with_session(&mut session)
            .unwrap()
    );
    assert_eq!(
        session
            .transcript()
            .iter()
            .map(|prompt| prompt.kind())
            .collect::<Vec<_>>(),
        [
            PromptKind::Select,
            PromptKind::MultiSelect,
            PromptKind::Input,
            PromptKind::Confirm
        ]
    );
    session.assert_finished().unwrap();
    let mut session = ScriptSession::new([Key::Enter]);
    assert_eq!(
        Input::new()
            .with_prompt("Name")
            .default("saved".to_owned())
            .interact_with_session(&mut session)
            .unwrap(),
        "saved"
    );
    let transcript = session.transcript();
    let last_write = transcript[0]
        .operations()
        .iter()
        .rposition(|record| matches!(record.operation(), OutputOperation::Write(_)))
        .unwrap();
    assert!(
        !transcript[0].operations()[last_write + 1..]
            .iter()
            .any(|record| matches!(record.operation(), OutputOperation::Clear))
    );
}

#[cfg(feature = "regex")]
#[test]
fn scripted_regex_constraints_are_the_same_enter_only_rules_as_terminal_input() {
    let mut session = ScriptSession::new([
        Key::Char('x'),
        Key::Char('_'),
        Key::Enter,
        Key::Backspace,
        Key::Char('y'),
        Key::Enter,
    ]);
    assert_eq!(
        Input::new()
            .pattern("[a-z]+")
            .interact_with_session(&mut session)
            .unwrap(),
        "xy"
    );
    assert!(has_text(
        &session.transcript()[0],
        "Value must match pattern"
    ));
}

#[cfg(feature = "fuzzy")]
#[test]
fn scripted_fuzzy_search_uses_the_actual_ranked_results_and_owned_extraction() {
    let mut session = ScriptSession::new([Key::Char('c'), Key::Char('t'), Key::Enter]);
    let value = Select::new()
        .item(Token(1), "git status")
        .item(Token(2), "cargo test")
        .search(SearchMode::Fuzzy)
        .interact_with_session(&mut session)
        .unwrap();
    assert_eq!(value.0, 2);
}

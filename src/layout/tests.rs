use super::*;
use crate::{
    CounterPosition, SearchMode,
    keyboard::Action,
    render::{self, RenderContext},
    state::{Confirmation, Item, State},
    theme::MinimalTheme,
};
use dialoguer::theme::{ColorfulTheme, SimpleTheme, Theme};
use std::fmt;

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
    State::new(&items(), SearchMode::Disabled, multiple, 0, 4, 0)
}
fn prompt(help: Option<&str>) -> PromptMetadata {
    PromptMetadata {
        question: "Package".into(),
        help: help.map(str::to_owned),
    }
}
fn layout() -> PromptLayout {
    PromptLayout {
        help_style: Style::new().force_styling(false),
        ..Default::default()
    }
}

fn frame(
    metadata: &PromptMetadata,
    layout: &PromptLayout,
    state: &State,
    theme: &dyn Theme,
    size: (usize, usize),
    counter: CounterPosition,
) -> Vec<String> {
    render::frame_configured(
        &items(),
        state,
        &RenderContext {
            display_text: None,
            report: true,
            prompt: metadata,
            layout,
            theme,
            counter,
        },
        size.0,
        size.1,
    )
    .unwrap()
}
fn plain(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|line| console::strip_ansi_codes(line).into_owned())
        .collect()
}
fn position(rows: &[String], text: &str) -> usize {
    rows.iter()
        .position(|row| row.contains(text))
        .unwrap_or_else(|| panic!("{text:?} missing from {rows:?}"))
}

#[test]
fn missing_empty_and_sanitized_empty_help_preserve_the_default_frame() {
    let expected = frame(
        &prompt(None),
        &layout(),
        &state(false),
        &SimpleTheme,
        (24, 100),
        CounterPosition::None,
    );
    for help in [None, Some(""), Some("  \n\r\t"), Some("\x1b[31m\x1b[0m")] {
        assert_eq!(
            frame(
                &prompt(help),
                &layout(),
                &state(false),
                &SimpleTheme,
                (24, 100),
                CounterPosition::None
            ),
            expected
        );
    }
}

#[test]
fn inline_help_precedes_the_themes_own_suffix_without_ansi_when_styles_are_disabled() {
    let layout = PromptLayout {
        keybindings_position: ContextPosition::Hidden,
        ..layout()
    };
    let rows = frame(
        &prompt(Some("Choose carefully")),
        &layout,
        &state(false),
        &SimpleTheme,
        (24, 100),
        CounterPosition::None,
    );
    assert_eq!(rows[0], "Package - Choose carefully:");
    assert!(rows.iter().all(|row| !row.contains('\x1b')));
}

#[test]
fn help_is_independently_styled_even_inside_a_bold_colored_question() {
    let theme = MinimalTheme {
        prompt_style: Style::new().white().bold().on_magenta().force_styling(true),
        prompt_suffix_style: Style::new().blue().force_styling(true),
        ..Default::default()
    };
    let colorful = ColorfulTheme {
        prompt_style: theme.prompt_style.clone(),
        ..Default::default()
    };
    let layout = PromptLayout {
        help_style: Style::new().dim().force_styling(true),
        keybindings_position: ContextPosition::Hidden,
        ..Default::default()
    };
    for theme in [&theme as &dyn Theme, &colorful, &SimpleTheme] {
        let rows = frame(
            &prompt(Some("Choose carefully")),
            &layout,
            &state(false),
            theme,
            (24, 120),
            CounterPosition::None,
        );
        assert!(
            rows[0].contains("\x1b[m\x1b[2mChoose carefully\x1b[m"),
            "{:?}",
            rows[0]
        );
        assert!(console::strip_ansi_codes(&rows[0]).contains("Package - Choose carefully"));
    }
}

#[test]
fn each_help_position_is_relative_to_the_question_choices_or_footer() {
    for place in [
        ContextPosition::Inline,
        ContextPosition::Above,
        ContextPosition::Below,
        ContextPosition::Footer,
        ContextPosition::Hidden,
    ] {
        let layout = PromptLayout {
            help_position: place,
            ..layout()
        };
        let rows = plain(&frame(
            &prompt(Some("Choose carefully")),
            &layout,
            &state(false),
            &SimpleTheme,
            (24, 140),
            CounterPosition::None,
        ));
        if place == ContextPosition::Hidden {
            assert!(!rows.join("\n").contains("Choose carefully"));
            continue;
        }
        let context = position(&rows, "Choose carefully");
        let question = position(&rows, "Package");
        match place {
            ContextPosition::Inline => assert_eq!(context, question),
            ContextPosition::Above => assert!(context < question),
            ContextPosition::Below => {
                assert!(question < context && context < position(&rows, "Alpha"))
            }
            ContextPosition::Footer => {
                assert!(position(&rows, "Delta") < context && context < position(&rows, "↑↓"))
            }
            ContextPosition::Hidden => unreachable!(),
        }
    }
}

#[test]
fn keyboard_hints_can_be_hidden_or_moved_without_changing_bindings() {
    for place in [
        ContextPosition::Inline,
        ContextPosition::Above,
        ContextPosition::Below,
        ContextPosition::Footer,
        ContextPosition::Hidden,
    ] {
        let layout = PromptLayout {
            keybindings_position: place,
            ..layout()
        };
        let rows = plain(&frame(
            &prompt(None),
            &layout,
            &state(false),
            &SimpleTheme,
            (24, 160),
            CounterPosition::None,
        ));
        if place == ContextPosition::Hidden {
            assert_eq!(rows.len(), 5);
            assert!(!rows.join("\n").contains("Enter"));
            continue;
        }
        let keys = position(&rows, "Enter confirm");
        let question = position(&rows, "Package");
        match place {
            ContextPosition::Inline => assert_eq!(keys, question),
            ContextPosition::Above => assert!(keys < question),
            ContextPosition::Below => assert!(question < keys && keys < position(&rows, "Alpha")),
            ContextPosition::Footer => assert!(position(&rows, "Delta") < keys),
            ContextPosition::Hidden => unreachable!(),
        }
    }
}

#[test]
fn proactive_limits_are_opt_in_and_do_not_replace_validation_errors() {
    let mut s = state(true);
    s.min = 1;
    s.max = 2;
    s.selected[0] = true;
    for place in [
        ContextPosition::Inline,
        ContextPosition::Above,
        ContextPosition::Below,
        ContextPosition::Footer,
        ContextPosition::Hidden,
    ] {
        let layout = PromptLayout {
            constraint_hints_position: place,
            keybindings_position: ContextPosition::Hidden,
            ..layout()
        };
        let rows = plain(&frame(
            &prompt(None),
            &layout,
            &s,
            &SimpleTheme,
            (24, 140),
            CounterPosition::None,
        ));
        assert_eq!(
            rows.join("\n").contains("Select between 1 and 2"),
            place != ContextPosition::Hidden
        );
    }
    s.selected.fill(true);
    let rows = plain(&frame(
        &prompt(None),
        &layout(),
        &s,
        &SimpleTheme,
        (24, 120),
        CounterPosition::None,
    ));
    assert!(position(&rows, "Select up to 2") > position(&rows, "Delta"));
    assert!(!rows.join("\n").contains("Select between"));
    s.selected = vec![true, false, false, false];
    s.max = 1;
    s.active = Some(1);
    s.apply(Action::Toggle, &items());
    let layout = PromptLayout {
        constraint_hints_position: ContextPosition::Footer,
        ..layout()
    };
    let rows = plain(&frame(
        &prompt(None),
        &layout,
        &s,
        &SimpleTheme,
        (24, 120),
        CounterPosition::None,
    ));
    assert!(rows.join("\n").contains("Select up to 1"));
    assert!(!rows.join("\n").contains("Select exactly 1"));
}

#[test]
fn counters_stay_on_the_question_or_footer_instead_of_attaching_to_help() {
    let mut s = state(true);
    s.max = 2;
    s.selected[0] = true;
    let layout = PromptLayout {
        help_position: ContextPosition::Below,
        keybindings_position: ContextPosition::Hidden,
        ..layout()
    };
    let rows = plain(&frame(
        &prompt(Some("Choose carefully")),
        &layout,
        &s,
        &SimpleTheme,
        (24, 100),
        CounterPosition::Prompt,
    ));
    assert!(rows[position(&rows, "Package")].contains("1/2"));
    assert!(!rows[position(&rows, "Choose carefully")].contains("1/2"));
    s.search = SearchMode::Typeahead;
    for c in "Beta".chars() {
        s.apply(Action::Text(c), &items());
    }
    let rows = plain(&frame(
        &prompt(Some("Choose carefully")),
        &layout,
        &s,
        &SimpleTheme,
        (24, 100),
        CounterPosition::Footer,
    ));
    assert_eq!(rows.last().unwrap(), "1/2");
    assert!(!rows.join("\n").contains("Alpha"));
    s.apply(Action::Invert, &items());
    let rows = plain(&frame(
        &prompt(None),
        &layout,
        &s,
        &SimpleTheme,
        (24, 100),
        CounterPosition::Footer,
    ));
    assert_eq!(rows.last().unwrap(), "3/2");
}

#[test]
fn inline_choices_never_append_to_below_heading_help_and_fallback_hints_are_vertical() {
    let mut s = state(false);
    s.inline = true;
    let layout = PromptLayout {
        help_position: ContextPosition::Below,
        ..layout()
    };
    let rows = plain(&frame(
        &prompt(Some("Choose carefully")),
        &layout,
        &s,
        &SimpleTheme,
        (24, 140),
        CounterPosition::None,
    ));
    assert!(rows[position(&rows, "Package")].contains("[> Alpha]"));
    assert!(!rows[position(&rows, "Choose carefully")].contains('['));
    let rows = plain(&frame(
        &prompt(None),
        &layout,
        &s,
        &SimpleTheme,
        (24, 20),
        CounterPosition::None,
    ));
    assert!(rows.last().unwrap().contains("↑↓ move"));
    assert!(!rows.last().unwrap().contains("←→"));
}

#[test]
fn help_and_separators_are_sanitized_before_library_styling() {
    let metadata = PromptMetadata {
        question: "\x1b[31mPackage\x1b[0m".into(),
        help: Some(" \x1b[2JChoose\ncarefully\t ".into()),
    };
    let layout = PromptLayout {
        help_separator: "\x1b[31m | \x1b[0m".into(),
        keybindings_position: ContextPosition::Hidden,
        ..layout()
    };
    let rows = frame(
        &metadata,
        &layout,
        &state(false),
        &SimpleTheme,
        (24, 100),
        CounterPosition::None,
    );
    assert_eq!(rows[0], "Package | Choose carefully:");
    assert!(
        rows.iter()
            .all(|row| !row.contains('\x1b') && !row.contains('\n') && !row.contains('\t'))
    );
}

#[test]
fn auto_wraps_help_while_explicit_and_legacy_overflow_remain_available() {
    let metadata = prompt(Some(
        "a longer explanation that needs several physical rows",
    ));
    let wrapped = plain(&frame(
        &metadata,
        &layout(),
        &state(false),
        &SimpleTheme,
        (24, 24),
        CounterPosition::None,
    ));
    assert!(position(&wrapped, "Alpha") > 1);
    let truncated = PromptLayout {
        heading_overflow: HeadingOverflow::Truncate,
        ..layout()
    };
    let rows = plain(&frame(
        &metadata,
        &truncated,
        &state(false),
        &SimpleTheme,
        (24, 24),
        CounterPosition::None,
    ));
    assert_eq!(position(&rows, "Alpha"), 1);
    let rows = plain(&frame(
        &prompt(Some("Context")),
        &PromptLayout::legacy(),
        &state(false),
        &SimpleTheme,
        (24, 100),
        CounterPosition::None,
    ));
    assert_eq!(rows[0], "Context");
    assert_eq!(rows[1], "Package:");
}

struct CustomTheme;

#[test]
fn logical_question_transforms_run_before_confirm_boundaries_and_leave_context_and_booleans_intact()
{
    use crate::theme::{DisplayRole, ThemeDecorator};
    let base = MinimalTheme::new();
    let seen = std::cell::RefCell::new(Vec::new());
    let display = |role, text: &str| {
        assert_eq!(role, DisplayRole::Question);
        assert_eq!(text, "Package");
        seen.borrow_mut().push(text.to_owned());
        // Even an accidental trim/rewrite cannot encounter or remove layout-owned boundaries.
        format!("\x1b[31mShown\x1b[0m\n{CONFIRM_BOUNDARY}")
    };
    for position in [ConfirmPosition::Inline, ConfirmPosition::Below] {
        let theme =
            ThemeDecorator::new(&base).on_confirm_prompt(|base, writer, question, default| {
                assert_eq!(default, Some(false));
                assert_eq!(
                    question.matches(CONFIRM_BOUNDARY).count(),
                    usize::from(position == ConfirmPosition::Below)
                );
                base.format_confirm_prompt(writer, question, default)
            });
        let mut s = state(false);
        s.active = Some(1);
        s.confirmation = Some(Confirmation {
            allow_cancel: true,
            wait_for_newline: false,
            show_default: true,
            interacted: false,
        });
        let metadata = prompt(Some("Separate context"));
        let layout = PromptLayout {
            confirm_position: position,
            help_position: ContextPosition::Inline,
            keybindings_position: ContextPosition::Hidden,
            ..layout()
        };
        let context = RenderContext {
            display_text: Some(&display),
            report: true,
            prompt: &metadata,
            layout: &layout,
            theme: &theme,
            counter: CounterPosition::None,
        };
        let rows = render::frame_configured(&items(), &s, &context, 24, 90).unwrap();
        let text = plain(&rows).join("\n");
        assert!(text.contains("Shown") && text.contains("Separate context"));
        assert!(!text.contains(CONFIRM_BOUNDARY));
        assert_eq!(
            position == ConfirmPosition::Below,
            position_of_buttons(&rows) > 0
        );
        let summary =
            render::summary_with_display(&items(), &s, "Package", &theme, Some(&display)).unwrap();
        assert!(console::strip_ansi_codes(&summary).ends_with("· No"));
    }
    assert_eq!(seen.borrow().len(), 4);
}

fn position_of_buttons(rows: &[String]) -> usize {
    rows.iter().position(|row| row.contains("Yes")).unwrap()
}
impl Theme for CustomTheme {
    fn format_select_prompt(&self, f: &mut dyn fmt::Write, prompt: &str) -> fmt::Result {
        write!(f, "CUSTOM<{prompt}>!")
    }
    fn format_multi_select_prompt(&self, f: &mut dyn fmt::Write, prompt: &str) -> fmt::Result {
        write!(f, "MULTI<{prompt}>!")
    }
    fn format_confirm_prompt(
        &self,
        f: &mut dyn fmt::Write,
        prompt: &str,
        _: Option<bool>,
    ) -> fmt::Result {
        write!(f, "CONFIRM<{prompt}>! yes/no")
    }
}

#[test]
fn custom_widget_specific_theme_hooks_still_own_the_heading_and_suffix() {
    let metadata = prompt(Some("Context"));
    let rows = plain(&frame(
        &metadata,
        &layout(),
        &state(false),
        &CustomTheme,
        (24, 140),
        CounterPosition::None,
    ));
    assert_eq!(rows[0], "CUSTOM<Package - Context>!");
    let rows = plain(&frame(
        &metadata,
        &layout(),
        &state(true),
        &CustomTheme,
        (24, 140),
        CounterPosition::None,
    ));
    assert_eq!(rows[0], "MULTI<Package - Context>!");
    let mut s = state(false);
    s.confirmation = Some(Confirmation {
        allow_cancel: true,
        wait_for_newline: false,
        show_default: true,
        interacted: false,
    });
    let rows = plain(&frame(
        &metadata,
        &layout(),
        &s,
        &CustomTheme,
        (24, 140),
        CounterPosition::None,
    ));
    assert_eq!(rows[0], "CONFIRM<Package - Context>! yes/no");
}

#[test]
fn contextual_rows_yield_to_an_actionable_option_in_tiny_terminals() {
    for place in [
        ContextPosition::Inline,
        ContextPosition::Above,
        ContextPosition::Below,
        ContextPosition::Footer,
        ContextPosition::Hidden,
    ] {
        let layout = PromptLayout {
            help_position: place,
            heading_overflow: HeadingOverflow::Wrap,
            ..layout()
        };
        for rows in 1..8 {
            for cols in 1..40 {
                let output = frame(
                    &prompt(Some("Context 界 e\u{301} 👩‍👩‍👧‍👦")),
                    &layout,
                    &state(false),
                    &SimpleTheme,
                    (rows, cols),
                    CounterPosition::None,
                );
                assert!(output.len() <= rows.saturating_sub(1).max(1));
                assert!(
                    output
                        .iter()
                        .all(|row| console::measure_text_width(row) < cols)
                );
                if cols >= 15 {
                    assert!(output.iter().any(|row| row.contains("Alpha")));
                }
            }
        }
    }
}

#[test]
fn confirmation_help_uses_the_same_metadata_without_decomposing_theme_buttons() {
    let mut s = state(false);
    s.confirmation = Some(Confirmation {
        allow_cancel: true,
        wait_for_newline: false,
        show_default: true,
        interacted: false,
    });
    for place in [
        ContextPosition::Inline,
        ContextPosition::Above,
        ContextPosition::Below,
        ContextPosition::Footer,
        ContextPosition::Hidden,
    ] {
        let layout = PromptLayout {
            help_position: place,
            ..layout()
        };
        let rows = plain(&frame(
            &prompt(Some("Choose carefully")),
            &layout,
            &s,
            &MinimalTheme::new(),
            (24, 140),
            CounterPosition::None,
        ));
        let question = position(&rows, "Package");
        assert!(rows[question].contains("Yes") && rows[question].contains("No"));
        match place {
            ContextPosition::Inline => {
                assert!(rows[question].contains("Package - Choose carefully ›"))
            }
            ContextPosition::Above => assert!(position(&rows, "Choose carefully") < question),
            ContextPosition::Below | ContextPosition::Footer => {
                assert!(question < position(&rows, "Choose carefully"))
            }
            ContextPosition::Hidden => assert!(!rows.join("\n").contains("Choose carefully")),
        }
    }
}

#[test]
fn below_confirmation_controls_follow_the_heading_and_below_context_with_or_without_help() {
    let mut s = state(false);
    s.active = Some(1);
    s.confirmation = Some(Confirmation {
        allow_cancel: true,
        wait_for_newline: false,
        show_default: true,
        interacted: false,
    });
    for help in [None, Some("Choose carefully"), Some("  ")] {
        for place in [
            ContextPosition::Inline,
            ContextPosition::Above,
            ContextPosition::Below,
            ContextPosition::Footer,
            ContextPosition::Hidden,
        ] {
            let layout = PromptLayout {
                confirm_position: ConfirmPosition::Below,
                help_position: place,
                keybindings_position: ContextPosition::Hidden,
                ..layout()
            };
            let rows = plain(&frame(
                &prompt(help),
                &layout,
                &s,
                &MinimalTheme::new(),
                (24, 90),
                CounterPosition::None,
            ));
            let heading = position(&rows, "Package");
            let buttons = position(&rows, "Yes");
            assert!(heading < buttons, "{rows:?}");
            assert!(rows[buttons].starts_with('›') && rows[buttons].contains("No"));
            if help == Some("Choose carefully") && place != ContextPosition::Hidden {
                let context = position(&rows, "Choose carefully");
                match place {
                    ContextPosition::Inline => assert_eq!(context, heading),
                    ContextPosition::Above => assert!(context < heading),
                    ContextPosition::Below => assert!(heading < context && context < buttons),
                    ContextPosition::Footer => assert!(buttons < context),
                    ContextPosition::Hidden => unreachable!(),
                }
            } else {
                assert_eq!(rows.len(), 2);
            }
            assert!(rows.iter().all(|row| !row.contains(CONFIRM_BOUNDARY)));
        }
    }
    let layout = PromptLayout {
        confirm_position: ConfirmPosition::Below,
        keybindings_position: ContextPosition::Hidden,
        ..layout()
    };
    let rows = frame(
        &PromptMetadata::default(),
        &layout,
        &s,
        &MinimalTheme::new(),
        (24, 90),
        CounterPosition::None,
    );
    assert_eq!(rows.len(), 1);
    assert!(console::strip_ansi_codes(&rows[0]).starts_with('›'));
}

#[test]
fn below_confirmation_preserves_multiline_custom_hooks_and_standard_dialoguer_themes() {
    struct MultilineTheme;
    impl Theme for MultilineTheme {
        fn format_confirm_prompt(
            &self,
            f: &mut dyn fmt::Write,
            prompt: &str,
            _: Option<bool>,
        ) -> fmt::Result {
            write!(
                f,
                "\x1b[1mcustom heading\n{prompt}\x1b[0mcontrols A\ncontrols B"
            )
        }
    }
    let mut s = state(false);
    s.confirmation = Some(Confirmation {
        allow_cancel: true,
        wait_for_newline: false,
        show_default: true,
        interacted: false,
    });
    let layout = PromptLayout {
        confirm_position: ConfirmPosition::Below,
        help_position: ContextPosition::Below,
        keybindings_position: ContextPosition::Hidden,
        ..layout()
    };
    let rows = plain(&frame(
        &prompt(Some("Context")),
        &layout,
        &s,
        &MultilineTheme,
        (24, 90),
        CounterPosition::None,
    ));
    assert_eq!(
        rows,
        [
            "custom heading",
            "Package",
            "Context",
            "controls A",
            "controls B"
        ]
    );
    let display = |_: crate::theme::DisplayRole, text: &str| format!("display {text}");
    let decorated = crate::theme::ThemeDecorator::new(&MultilineTheme);
    let metadata = prompt(Some("Context"));
    let composed = render::frame_configured(
        &items(),
        &s,
        &RenderContext {
            display_text: Some(&display),
            report: true,
            prompt: &metadata,
            layout: &layout,
            theme: &decorated,
            counter: CounterPosition::None,
        },
        24,
        90,
    )
    .unwrap();
    assert_eq!(
        plain(&composed),
        [
            "custom heading",
            "display Package",
            "Context",
            "controls A",
            "controls B"
        ]
    );
    assert!(composed[0].contains("\x1b[1m"));
    for theme in [&SimpleTheme as &dyn Theme, &ColorfulTheme::default()] {
        let rows = plain(&frame(
            &prompt(Some("Context")),
            &layout,
            &s,
            theme,
            (24, 90),
            CounterPosition::None,
        ));
        assert!(position(&rows, "Package") < position(&rows, "Context"));
        assert!(rows.iter().all(|row| !row.contains(CONFIRM_BOUNDARY)));
    }
    for rows in 1..6 {
        for cols in 12..45 {
            let output = frame(
                &prompt(Some("A long explanation with Unicode 界 and 👩‍👩‍👧‍👦")),
                &layout,
                &s,
                &MinimalTheme::new(),
                (rows, cols),
                CounterPosition::None,
            );
            assert!(output.len() <= rows.saturating_sub(1).max(1));
            assert!(
                output
                    .iter()
                    .all(|row| console::measure_text_width(row) < cols)
            );
            let text = plain(&output).join("\n");
            assert!(
                text.contains("Yes") || text.contains("No"),
                "{rows}x{cols}: {text:?}"
            );
        }
    }
}

#[test]
fn prompt_help_does_not_become_searchable_option_content() {
    let mut s = state(false);
    s.search = SearchMode::Typeahead;
    for c in "carefully".chars() {
        s.apply(Action::Text(c), &items());
    }
    assert!(s.visible.is_empty());
    let rows = plain(&frame(
        &prompt(Some("Choose carefully")),
        &layout(),
        &s,
        &SimpleTheme,
        (24, 100),
        CounterPosition::None,
    ));
    assert!(rows.join("\n").contains("No matching options"));
}

#[test]
fn tiny_confirmation_frames_retain_a_button_instead_of_optional_context() {
    let mut s = state(false);
    s.inline = true;
    s.active = Some(1);
    s.confirmation = Some(Confirmation {
        allow_cancel: true,
        wait_for_newline: false,
        show_default: true,
        interacted: false,
    });
    for place in [
        ContextPosition::Inline,
        ContextPosition::Above,
        ContextPosition::Below,
        ContextPosition::Footer,
    ] {
        let layout = PromptLayout {
            help_position: place,
            ..layout()
        };
        for rows in 1..6 {
            for cols in 12..45 {
                let output = frame(
                    &prompt(Some("A long contextual explanation with Unicode 界 and 👩‍👩‍👧‍👦")),
                    &layout,
                    &s,
                    &MinimalTheme::new(),
                    (rows, cols),
                    CounterPosition::None,
                );
                assert!(output.len() <= rows.saturating_sub(1).max(1));
                let text = plain(&output).join("\n");
                assert!(
                    text.contains("Yes") || text.contains("No"),
                    "{rows}x{cols}: {text:?}"
                );
            }
        }
    }
}

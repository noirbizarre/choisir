#[cfg(test)]
use crate::Error;
use crate::{
    Result,
    backend::{Backend, Event as BackendEvent, Operation},
    keyboard,
    render::{self, RenderContext},
    state::{Item, Outcome, State},
};
#[cfg(test)]
use console::Key;

// Scripted closures exercise the production event loop without a terminal framework.
#[cfg(test)]
pub(crate) fn drive<T>(
    items: &[Item<T>],
    state: &mut State,
    mut read: impl FnMut() -> Result<Key>,
    draw: impl FnMut(&mut State) -> Result<()>,
) -> Result<bool> {
    drive_events(items, state, || read().map(BackendEvent::Key), draw)
}

fn drive_events<T>(
    items: &[Item<T>],
    state: &mut State,
    mut read: impl FnMut() -> Result<BackendEvent>,
    mut draw: impl FnMut(&mut State) -> Result<()>,
) -> Result<bool> {
    loop {
        draw(state)?;
        let BackendEvent::Key(key) = read()? else {
            continue;
        };
        let action = keyboard::decode_for_state(key, state);
        match state.apply(action, items) {
            Outcome::Accept => return Ok(true),
            Outcome::Cancel => return Ok(false),
            Outcome::Continue => {}
        }
    }
}

pub(crate) fn run<T>(
    backend: &dyn Backend,
    items: &[Item<T>],
    state: &mut State,
    context: &RenderContext<'_>,
) -> Result<bool> {
    // Widget entrypoints perform preflight/attendance and acquire application guards before calling us.
    let mut session = SelectionSession {
        backend,
        previous: 0,
    };
    backend.execute(Operation::Hide)?;
    let result = drive_events(
        items,
        state,
        || backend.read_event(),
        |state| {
            let (rows, cols) = backend.size();
            let frame =
                render::frame_with_navigation(items, state, context, rows as usize, cols as usize)?;
            backend.execute(Operation::Flush)?;
            redraw(
                &mut session.previous,
                &frame.rows,
                |rows| backend.execute(Operation::ClearLastLines(rows)),
                |text| backend.execute(Operation::WriteLine(text)),
            )?;
            backend.execute(Operation::Flush)?;
            // Publish targets only after the frame really reached the terminal.
            state.navigation = Some(frame.navigation);
            backend.observe_frame((rows, cols), &frame.rows, None);
            Ok(())
        },
    );
    let accepted = finish(
        items,
        state,
        context,
        &mut session.previous,
        result,
        |rows| {
            backend.execute(Operation::Flush)?;
            backend.execute(Operation::ClearLastLines(rows))
        },
        |text| backend.execute(Operation::WriteLine(text)),
    )?;
    backend.execute(Operation::Flush)?;
    Ok(accepted)
}

struct SelectionSession<'a> {
    backend: &'a dyn Backend,
    previous: usize,
}

impl Drop for SelectionSession<'_> {
    fn drop(&mut self) {
        if self.previous > 0 {
            let _ = self.backend.execute(Operation::Flush);
            // Flush failure must not prevent clearing or cursor restoration during unwinding.
            let _ = self
                .backend
                .execute(Operation::ClearLastLines(self.previous));
        }
        let _ = self.backend.execute(Operation::Show);
        let _ = self.backend.execute(Operation::Flush);
    }
}

pub(crate) fn finish<T>(
    items: &[Item<T>],
    state: &State,
    context: &RenderContext<'_>,
    previous: &mut usize,
    result: Result<bool>,
    clear: impl FnOnce(usize) -> Result<()>,
    write: impl FnOnce(&str) -> Result<()>,
) -> Result<bool> {
    // Always attempt cleanup, preserving the original interaction error if cleanup also fails.
    let cleanup = clear_frame(previous, clear);
    let accepted = result?;
    cleanup?;
    if accepted && context.report {
        write(&render::summary_with_display(
            items,
            state,
            &context.prompt.question,
            context.theme,
            context.display_text,
        )?)?;
    }
    Ok(accepted)
}

fn clear_frame(previous: &mut usize, clear: impl FnOnce(usize) -> Result<()>) -> Result<()> {
    clear(*previous)?;
    *previous = 0;
    Ok(())
}

fn redraw(
    previous: &mut usize,
    frame: &[String],
    clear: impl FnOnce(usize) -> Result<()>,
    write: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    clear_frame(previous, clear)?;
    // Keep a single write so a terminal never observes separate partially redrawn rows.
    write(&frame.join("\n"))?;
    *previous = frame.len();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ContextPosition, CounterPosition, PromptLayout, SearchMode, layout::PromptMetadata,
        state::Confirmation,
    };
    use dialoguer::theme::SimpleTheme;
    use std::cell::{Cell, RefCell};

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Clear(usize),
        Write(String),
    }

    fn items() -> Vec<Item<usize>> {
        ["Alpha", "Beta", "Gamma", "Delta"]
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

    #[test]
    fn page_geometry_tracks_resize_filtering_and_cleanup_on_acceptance_and_cancellation() {
        for accept in [false, true] {
            let items: Vec<_> = (0..20)
                .map(|value| Item {
                    value,
                    label: format!("Option {value}"),
                    description: None,
                    selected: false,
                })
                .collect();
            let mut state = State::new(&items, SearchMode::Typeahead, false, 0, items.len(), 0);
            state.page_navigation = true;
            state.vim_navigation = true;
            let metadata = PromptMetadata {
                question: "Options".into(),
                help: None,
            };
            let layout = PromptLayout {
                keybindings_position: ContextPosition::Hidden,
                ..Default::default()
            };
            let context = RenderContext {
                display_text: None,
                report: true,
                prompt: &metadata,
                layout: &layout,
                theme: &SimpleTheme,
                counter: CounterPosition::None,
            };
            let mut sizes = [(7, 90), (12, 25), (8, 60), (10, 90), (6, 90)].into_iter();
            let mut keys = [
                Key::PageDown,
                Key::Char('z'),
                Key::Escape,
                Key::PageDown,
                if accept { Key::Enter } else { Key::CtrlC },
            ]
            .into_iter();
            let mut previous = 0;
            let mut heights = Vec::new();
            let events = RefCell::new(Vec::new());
            let result = drive(
                &items,
                &mut state,
                || Ok(keys.next().unwrap()),
                |state| {
                    let (rows, cols) = sizes.next().unwrap();
                    let frame = render::frame_with_navigation(&items, state, &context, rows, cols)?;
                    if state.query == "z" {
                        assert!(state.visible.is_empty());
                        assert_eq!(frame.navigation.page_down, None);
                    }
                    heights.push(frame.rows.len());
                    redraw(
                        &mut previous,
                        &frame.rows,
                        |rows| {
                            events.borrow_mut().push(Event::Clear(rows));
                            Ok(())
                        },
                        |text| {
                            events.borrow_mut().push(Event::Write(text.into()));
                            Ok(())
                        },
                    )?;
                    state.navigation = Some(frame.navigation);
                    Ok(())
                },
            );
            assert_eq!(
                finish(
                    &items,
                    &state,
                    &context,
                    &mut previous,
                    result,
                    |rows| {
                        events.borrow_mut().push(Event::Clear(rows));
                        Ok(())
                    },
                    |text| {
                        events.borrow_mut().push(Event::Write(text.into()));
                        Ok(())
                    }
                )
                .unwrap(),
                accept
            );
            assert_eq!(state.active, Some(8));
            let events = events.into_inner();
            let cleared: Vec<_> = events
                .iter()
                .filter_map(|event| match event {
                    Event::Clear(rows) => Some(*rows),
                    _ => None,
                })
                .collect();
            assert_eq!(
                cleared,
                std::iter::once(0).chain(heights).collect::<Vec<_>>()
            );
            assert_eq!(previous, 0);
            if accept {
                assert_eq!(
                    events.last(),
                    Some(&Event::Write("Options: Option 8".into()))
                );
            } else {
                assert!(matches!(events.last(), Some(Event::Clear(_))));
            }
        }
    }

    #[test]
    fn summary_transformations_use_each_original_answer_and_are_skipped_with_reporting_or_acceptance_disabled()
     {
        use crate::theme::DisplayRole;
        let items = items();
        let mut state = State::new(&items, SearchMode::Disabled, true, 0, items.len(), 0);
        state.selected[0] = true;
        state.selected[2] = true;
        let metadata = PromptMetadata {
            question: "Q".into(),
            help: None,
        };
        let layout = PromptLayout::default();
        for report in [false, true] {
            for accepted in [false, true] {
                let calls = RefCell::new(Vec::new());
                let display = |role, text: &str| {
                    calls.borrow_mut().push((role, text.to_owned()));
                    text.to_owned()
                };
                let context = RenderContext {
                    display_text: Some(&display),
                    report,
                    prompt: &metadata,
                    layout: &layout,
                    theme: &SimpleTheme,
                    counter: CounterPosition::None,
                };
                let mut previous = 5;
                assert_eq!(
                    finish(
                        &items,
                        &state,
                        &context,
                        &mut previous,
                        Ok(accepted),
                        |_| Ok(()),
                        |_| Ok(())
                    )
                    .unwrap(),
                    accepted
                );
                assert_eq!(previous, 0);
                if report && accepted {
                    assert_eq!(
                        *calls.borrow(),
                        [
                            (DisplayRole::Question, "Q".into()),
                            (DisplayRole::AcceptedAnswer, "Alpha".into()),
                            (DisplayRole::AcceptedAnswer, "Gamma".into())
                        ]
                    );
                } else {
                    assert!(calls.borrow().is_empty());
                }
            }
        }
    }

    #[test]
    fn reporting_disabled_skips_failing_summary_hooks_but_always_clears_the_frame() {
        use std::fmt;
        struct BrokenSummaries {
            single: Cell<usize>,
            multiple: Cell<usize>,
        }
        impl dialoguer::theme::Theme for BrokenSummaries {
            fn format_select_prompt_selection(
                &self,
                _: &mut dyn fmt::Write,
                _: &str,
                _: &str,
            ) -> fmt::Result {
                self.single.set(self.single.get() + 1);
                Err(fmt::Error)
            }
            fn format_multi_select_prompt_selection(
                &self,
                _: &mut dyn fmt::Write,
                _: &str,
                _: &[&str],
            ) -> fmt::Result {
                self.multiple.set(self.multiple.get() + 1);
                Err(fmt::Error)
            }
        }
        for multiple in [false, true] {
            for report in [false, true] {
                for accepted in [false, true] {
                    let items = items();
                    let mut state =
                        State::new(&items, SearchMode::Disabled, multiple, 0, items.len(), 0);
                    state.selected[0] = true;
                    assert!(state.confirmation.is_none());
                    let metadata = PromptMetadata {
                        question: "Question".into(),
                        help: Some("Full contextual frame".into()),
                    };
                    let layout = PromptLayout::default();
                    let theme = BrokenSummaries {
                        single: Cell::new(0),
                        multiple: Cell::new(0),
                    };
                    let context = RenderContext {
                        display_text: None,
                        report,
                        prompt: &metadata,
                        layout: &layout,
                        theme: &theme,
                        counter: CounterPosition::Footer,
                    };
                    let mut previous = render::frame_configured(&items, &state, &context, 24, 40)
                        .unwrap()
                        .len();
                    let height = previous;
                    let cleared = Cell::new(false);
                    let result = finish(
                        &items,
                        &state,
                        &context,
                        &mut previous,
                        Ok(accepted),
                        |rows| {
                            assert_eq!(rows, height);
                            assert_eq!(theme.single.get() + theme.multiple.get(), 0);
                            cleared.set(true);
                            Ok(())
                        },
                        |_| {
                            panic!(
                                "neither a skipped nor failing formatter may reach summary writing"
                            )
                        },
                    );
                    assert!(cleared.get());
                    assert_eq!(previous, 0);
                    if accepted && report {
                        assert!(matches!(result, Err(Error::Theme(_))));
                    } else {
                        assert_eq!(result.unwrap(), accepted);
                    }
                    assert_eq!(
                        theme.single.get(),
                        usize::from(accepted && report && !multiple)
                    );
                    assert_eq!(
                        theme.multiple.get(),
                        usize::from(accepted && report && multiple)
                    );

                    previous = height;
                    let error = finish(
                        &items,
                        &state,
                        &context,
                        &mut previous,
                        Ok(accepted),
                        |_| Err(std::io::Error::other("clear failed").into()),
                        |_| panic!("cleanup failure must stop reporting"),
                    )
                    .unwrap_err();
                    assert!(error.to_string().contains("clear failed"));
                    assert_eq!(previous, height);
                }
            }
        }
    }

    #[test]
    fn redraws_clear_every_old_heading_row_on_resize_validation_acceptance_and_cancellation() {
        for report in [false, true] {
            for accept in [false, true] {
                let items = items();
                let mut state = State::new(&items, SearchMode::Disabled, true, 1, 2, 0);
                let metadata = PromptMetadata { question: "Package".into(), help: Some("Choose at least one package from the list; selections stay stable while filtering.".into()) };
                let layout = PromptLayout::default();
                let context = RenderContext {
                    display_text: None,
                    report,
                    prompt: &metadata,
                    layout: &layout,
                    theme: &SimpleTheme,
                    counter: CounterPosition::None,
                };
                let events = RefCell::new(Vec::new());
                let mut heights = Vec::new();
                let mut previous = 0;
                let mut sizes = [(24, 80), (12, 28), (24, 100)].into_iter();
                let mut keys = [
                    Key::Enter,
                    Key::Char(' '),
                    if accept { Key::Enter } else { Key::Escape },
                ]
                .into_iter();
                let result = drive(
                    &items,
                    &mut state,
                    || Ok(keys.next().unwrap()),
                    |state| {
                        let (rows, cols) = sizes.next().unwrap();
                        let frame = render::frame_configured(&items, state, &context, rows, cols)?;
                        heights.push(frame.len());
                        redraw(
                            &mut previous,
                            &frame,
                            |rows| {
                                events.borrow_mut().push(Event::Clear(rows));
                                Ok(())
                            },
                            |text| {
                                events.borrow_mut().push(Event::Write(text.into()));
                                Ok(())
                            },
                        )
                    },
                );
                assert_eq!(
                    finish(
                        &items,
                        &state,
                        &context,
                        &mut previous,
                        result,
                        |rows| {
                            events.borrow_mut().push(Event::Clear(rows));
                            Ok(())
                        },
                        |text| {
                            events.borrow_mut().push(Event::Write(text.into()));
                            Ok(())
                        }
                    )
                    .unwrap(),
                    accept
                );
                assert_eq!(previous, 0);
                assert!(heights.windows(2).any(|pair| pair[0] != pair[1]));
                let events = events.into_inner();
                let cleared: Vec<_> = events
                    .iter()
                    .filter_map(|event| {
                        if let Event::Clear(rows) = event {
                            Some(*rows)
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(
                    cleared,
                    std::iter::once(0).chain(heights).collect::<Vec<_>>()
                );
                if accept && report {
                    assert_eq!(events.last(), Some(&Event::Write("Package: Alpha".into())));
                } else {
                    assert!(matches!(events.last(), Some(Event::Clear(_))));
                }
            }
        }
    }

    #[test]
    fn confirmation_redraws_clear_every_row_in_both_placements_on_resize_and_cancellation() {
        use crate::ConfirmPosition;
        for position in [ConfirmPosition::Inline, ConfirmPosition::Below] {
            for report in [false, true] {
                for ending in [Key::Enter, Key::Escape, Key::CtrlC, Key::Char('q')] {
                    let accepted = ending == Key::Enter;
                    let items: Vec<_> = items().into_iter().take(2).collect();
                    let mut state = State::new(&items, SearchMode::Disabled, false, 0, 2, 0);
                    state.active = Some(1);
                    state.confirmation = Some(Confirmation {
                        allow_cancel: true,
                        wait_for_newline: true,
                        show_default: false,
                        interacted: false,
                    });
                    let metadata = PromptMetadata {
                        question: "A long confirmation question with Unicode 界".into(),
                        help: Some("Context to clear after resizing".into()),
                    };
                    let layout = PromptLayout {
                        confirm_position: position,
                        help_position: ContextPosition::Below,
                        ..Default::default()
                    };
                    let context = RenderContext {
                        display_text: None,
                        report,
                        prompt: &metadata,
                        layout: &layout,
                        theme: &crate::theme::MinimalTheme::new(),
                        counter: CounterPosition::None,
                    };
                    let events = RefCell::new(Vec::new());
                    let mut heights = Vec::new();
                    let mut previous = 0;
                    let mut sizes = [(24, 90), (8, 23), (24, 60)].into_iter();
                    let mut keys = [Key::Char('y'), Key::ArrowRight, ending].into_iter();
                    let result = drive(
                        &items,
                        &mut state,
                        || Ok(keys.next().unwrap()),
                        |state| {
                            let (rows, cols) = sizes.next().unwrap();
                            let frame =
                                render::frame_configured(&items, state, &context, rows, cols)?;
                            assert!(
                                frame
                                    .iter()
                                    .all(|row| !row.contains(crate::layout::CONFIRM_BOUNDARY))
                            );
                            heights.push(frame.len());
                            redraw(
                                &mut previous,
                                &frame,
                                |rows| {
                                    events.borrow_mut().push(Event::Clear(rows));
                                    Ok(())
                                },
                                |text| {
                                    events.borrow_mut().push(Event::Write(text.into()));
                                    Ok(())
                                },
                            )
                        },
                    );
                    assert_eq!(
                        finish(
                            &items,
                            &state,
                            &context,
                            &mut previous,
                            result,
                            |rows| {
                                events.borrow_mut().push(Event::Clear(rows));
                                Ok(())
                            },
                            |text| {
                                events.borrow_mut().push(Event::Write(text.into()));
                                Ok(())
                            }
                        )
                        .unwrap(),
                        accepted
                    );
                    assert_eq!(previous, 0);
                    assert!(heights.windows(2).any(|pair| pair[0] != pair[1]));
                    let events = events.into_inner();
                    let cleared: Vec<_> = events
                        .iter()
                        .filter_map(|event| match event {
                            Event::Clear(rows) => Some(*rows),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(
                        cleared,
                        std::iter::once(0).chain(heights).collect::<Vec<_>>()
                    );
                    if accepted && report {
                        let Some(Event::Write(summary)) = events.last() else {
                            panic!("missing summary")
                        };
                        let summary = console::strip_ansi_codes(summary);
                        assert!(summary.ends_with("· No"));
                        assert!(!summary.contains("Context") && !summary.contains('\n'));
                    } else {
                        assert!(matches!(events.last(), Some(Event::Clear(_))));
                    }
                }
            }
        }
    }

    #[test]
    fn report_false_still_cleans_context_but_does_not_format_an_answer() {
        let items = items();
        let mut state = State::new(&items, SearchMode::Disabled, false, 0, 4, 0);
        state.confirmation = Some(Confirmation {
            allow_cancel: true,
            wait_for_newline: false,
            show_default: true,
            interacted: false,
        });
        let metadata = PromptMetadata {
            question: "Question".into(),
            help: Some("Context to clean up".into()),
        };
        let layout = PromptLayout {
            help_position: ContextPosition::Above,
            ..Default::default()
        };
        let context = RenderContext {
            display_text: None,
            report: false,
            prompt: &metadata,
            layout: &layout,
            theme: &SimpleTheme,
            counter: CounterPosition::None,
        };
        let mut previous = render::frame_configured(&items, &state, &context, 24, 30)
            .unwrap()
            .len();
        let expected = previous;
        assert!(
            finish(
                &items,
                &state,
                &context,
                &mut previous,
                Ok(true),
                |rows| {
                    assert_eq!(rows, expected);
                    Ok(())
                },
                |_| panic!("report(false) must not write a summary")
            )
            .unwrap()
        );
        assert_eq!(previous, 0);
    }

    #[test]
    fn cleanup_failures_do_not_replace_the_original_interaction_error() {
        for report in [false, true] {
            let items = items();
            let state = State::new(&items, SearchMode::Disabled, false, 0, 4, 0);
            let metadata = PromptMetadata::default();
            let layout = PromptLayout::default();
            let context = RenderContext {
                display_text: None,
                report,
                prompt: &metadata,
                layout: &layout,
                theme: &SimpleTheme,
                counter: CounterPosition::None,
            };
            let mut previous = 3;
            let error = finish(
                &items,
                &state,
                &context,
                &mut previous,
                Err(std::io::Error::other("read failed").into()),
                |_| Err(std::io::Error::other("clear failed").into()),
                |_| panic!("failed interaction must not report an answer"),
            )
            .unwrap_err();
            assert!(error.to_string().contains("read failed"));
            assert_eq!(previous, 3);
        }
    }

    #[test]
    fn a_failed_redraw_does_not_record_an_unwritten_frame() {
        let mut previous = 3;
        let error = redraw(
            &mut previous,
            &["new heading".into(), "choice".into()],
            |rows| {
                assert_eq!(rows, 3);
                Ok(())
            },
            |_| Err(std::io::Error::other("write failed").into()),
        )
        .unwrap_err();
        assert!(error.to_string().contains("write failed"));
        assert_eq!(previous, 0);
    }

    #[test]
    fn every_widgets_completed_summary_omits_context_hints_and_counters() {
        let items = items();
        for kind in 0..3 {
            let mut state = State::new(&items, SearchMode::Disabled, kind == 1, 0, 4, 0);
            state.selected[0] = true;
            if kind == 1 {
                state.min = 1;
                state.max = 2;
            }
            if kind == 2 {
                state.confirmation = Some(Confirmation {
                    allow_cancel: true,
                    wait_for_newline: false,
                    show_default: true,
                    interacted: false,
                });
            }
            for position in [
                ContextPosition::Inline,
                ContextPosition::Above,
                ContextPosition::Below,
                ContextPosition::Footer,
            ] {
                let metadata = PromptMetadata {
                    question: "Question".into(),
                    help: Some("Discard this context".into()),
                };
                let layout = PromptLayout {
                    help_position: position,
                    constraint_hints_position: ContextPosition::Above,
                    ..Default::default()
                };
                let theme = crate::theme::MinimalTheme::new();
                let context = RenderContext {
                    display_text: None,
                    report: true,
                    prompt: &metadata,
                    layout: &layout,
                    theme: &theme,
                    counter: CounterPosition::Prompt,
                };
                let mut previous = render::frame_configured(&items, &state, &context, 24, 120)
                    .unwrap()
                    .len();
                let mut summary = String::new();
                assert!(
                    finish(
                        &items,
                        &state,
                        &context,
                        &mut previous,
                        Ok(true),
                        |_| Ok(()),
                        |text| {
                            summary = console::strip_ansi_codes(text).into_owned();
                            Ok(())
                        }
                    )
                    .unwrap()
                );
                assert_eq!(
                    summary,
                    if kind == 2 {
                        "Question · Yes"
                    } else {
                        "Question · Alpha"
                    }
                );
            }
        }
    }

    #[test]
    fn description_rows_share_resize_and_session_cleanup_with_prompt_context() {
        use crate::DescriptionPosition;
        for report in [false, true] {
            for position in [DescriptionPosition::Below, DescriptionPosition::Inline] {
                for accept in [false, true] {
                    let mut items = items();
                    for item in &mut items {
                        item.description = Some(format!("Details for option {}", item.value));
                    }
                    let mut state = State::new(&items, SearchMode::Disabled, false, 0, 4, 0);
                    state.active = Some(3);
                    let metadata = PromptMetadata {
                        question: "Options".into(),
                        help: Some(
                            "Context explaining the choice while the terminal changes size".into(),
                        ),
                    };
                    let layout = PromptLayout {
                        help_position: ContextPosition::Footer,
                        description_position: position,
                        ..Default::default()
                    };
                    let context = RenderContext {
                        display_text: None,
                        report,
                        prompt: &metadata,
                        layout: &layout,
                        theme: &SimpleTheme,
                        counter: CounterPosition::None,
                    };
                    let events = RefCell::new(Vec::new());
                    let mut heights = Vec::new();
                    let mut previous = 0;
                    for (rows, cols) in [(24, 28), (24, 80), (7, 35)] {
                        let frame =
                            render::frame_configured(&items, &state, &context, rows, cols).unwrap();
                        assert!(
                            frame
                                .iter()
                                .any(|row| console::strip_ansi_codes(row).contains("Delta"))
                        );
                        heights.push(frame.len());
                        redraw(
                            &mut previous,
                            &frame,
                            |rows| {
                                events.borrow_mut().push(Event::Clear(rows));
                                Ok(())
                            },
                            |text| {
                                events.borrow_mut().push(Event::Write(text.into()));
                                Ok(())
                            },
                        )
                        .unwrap();
                    }
                    assert_eq!(
                        finish(
                            &items,
                            &state,
                            &context,
                            &mut previous,
                            Ok(accept),
                            |rows| {
                                events.borrow_mut().push(Event::Clear(rows));
                                Ok(())
                            },
                            |text| {
                                events.borrow_mut().push(Event::Write(text.into()));
                                Ok(())
                            }
                        )
                        .unwrap(),
                        accept
                    );
                    assert_eq!(previous, 0);
                    assert!(heights.windows(2).any(|pair| pair[0] != pair[1]));
                    let events = events.into_inner();
                    let clears: Vec<_> = events
                        .iter()
                        .filter_map(|event| {
                            if let Event::Clear(rows) = event {
                                Some(*rows)
                            } else {
                                None
                            }
                        })
                        .collect();
                    assert_eq!(
                        clears,
                        std::iter::once(0).chain(heights).collect::<Vec<_>>()
                    );
                    if accept && report {
                        assert_eq!(events.last(), Some(&Event::Write("Options: Delta".into())));
                    } else {
                        assert!(matches!(events.last(), Some(Event::Clear(_))));
                    }
                }
            }
        }
    }

    #[test]
    fn selection_session_restores_owned_rows_and_cursor_on_unwind_even_if_flush_fails() {
        struct Recording {
            events: RefCell<Vec<String>>,
            fail_flush: Cell<bool>,
        }
        impl Backend for Recording {
            fn attended(&self) -> bool {
                true
            }
            fn size(&self) -> (u16, u16) {
                (24, 80)
            }
            fn read_event(&self) -> Result<BackendEvent> {
                panic!("no reads during cleanup")
            }
            fn execute(&self, operation: Operation<'_>) -> Result<()> {
                self.events.borrow_mut().push(format!("{operation:?}"));
                if matches!(operation, Operation::Flush) && self.fail_flush.replace(false) {
                    return Err(std::io::Error::other("flush failed").into());
                }
                Ok(())
            }
        }
        let backend = Recording {
            events: RefCell::new(Vec::new()),
            fail_flush: Cell::new(false),
        };
        {
            let _guard = SelectionSession {
                backend: &backend,
                previous: 0,
            };
        }
        assert_eq!(*backend.events.borrow(), ["Show", "Flush"]);
        backend.events.borrow_mut().clear();
        backend.fail_flush.set(true);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = SelectionSession {
                backend: &backend,
                previous: 3,
            };
            panic!("theme panic");
        }));
        assert!(result.is_err());
        assert_eq!(
            *backend.events.borrow(),
            ["Flush", "ClearLastLines(3)", "Show", "Flush"]
        );
    }
}

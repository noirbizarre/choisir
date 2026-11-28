use crate::{
    Error, Result, keyboard,
    render::{self, RenderContext},
    state::{Item, Outcome, State},
};
use console::{Key, Term};

// The guard restores cursor visibility even if formatting or terminal I/O fails.
struct Cursor<F: FnMut()>(F);
impl<F: FnMut()> Drop for Cursor<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

// Scripted closures exercise the production event loop without a terminal framework.
pub(crate) fn drive<T>(
    items: &[Item<T>],
    state: &mut State,
    mut read: impl FnMut() -> Result<Key>,
    mut draw: impl FnMut(&mut State) -> Result<()>,
) -> Result<bool> {
    loop {
        draw(state)?;
        let key = read()?;
        let action = keyboard::decode_for_state(key, state);
        match state.apply(action, items) {
            Outcome::Accept => return Ok(true),
            Outcome::Cancel => return Ok(false),
            Outcome::Continue => {}
        }
    }
}

pub(crate) fn run<T>(
    term: &Term,
    items: &[Item<T>],
    state: &mut State,
    context: &RenderContext<'_>,
) -> Result<bool> {
    if !term.is_term() {
        return Err(Error::NotTerminal);
    }
    let _cursor = Cursor(|| {
        let _ = term.show_cursor();
        let _ = term.flush();
    });
    term.hide_cursor()?;
    let mut previous = 0;
    let result = drive(
        items,
        state,
        || Ok(term.read_key_raw()?),
        |state| {
            let (rows, cols) = term.size();
            let frame =
                render::frame_with_navigation(items, state, context, rows as usize, cols as usize)?;
            term.flush()?;
            redraw(
                &mut previous,
                &frame.rows,
                |rows| Ok(term.clear_last_lines(rows)?),
                |text| Ok(term.write_line(text)?),
            )?;
            term.flush()?;
            // Publish targets only after the frame really reached the terminal.
            state.navigation = Some(frame.navigation);
            Ok(())
        },
    );
    let accepted = finish(
        items,
        state,
        context,
        &mut previous,
        result,
        |rows| {
            term.flush()?;
            Ok(term.clear_last_lines(rows)?)
        },
        |text| Ok(term.write_line(text)?),
    )?;
    term.flush()?;
    Ok(accepted)
}

fn finish<T>(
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
    if accepted
        && state
            .confirmation
            .as_ref()
            .is_none_or(|confirmation| confirmation.report)
    {
        write(&render::summary(
            items,
            state,
            &context.prompt.question,
            context.theme,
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
    fn redraws_clear_every_old_heading_row_on_resize_validation_acceptance_and_cancellation() {
        for accept in [false, true] {
            let items = items();
            let mut state = State::new(&items, SearchMode::Disabled, true, 1, 2, 0);
            let metadata = PromptMetadata { question: "Package".into(), help: Some("Choose at least one package from the list; selections stay stable while filtering.".into()) };
            let layout = PromptLayout::default();
            let context = RenderContext {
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
            if accept {
                assert_eq!(events.last(), Some(&Event::Write("Package: Alpha".into())));
            } else {
                assert!(matches!(events.last(), Some(Event::Clear(_))));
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
                        report,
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
            report: false,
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
        let items = items();
        let state = State::new(&items, SearchMode::Disabled, false, 0, 4, 0);
        let metadata = PromptMetadata::default();
        let layout = PromptLayout::default();
        let context = RenderContext {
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
                    report: true,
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
                if accept {
                    assert_eq!(events.last(), Some(&Event::Write("Options: Delta".into())));
                } else {
                    assert!(matches!(events.last(), Some(Event::Clear(_))));
                }
            }
        }
    }

    #[test]
    fn cursor_restoration_runs_on_normal_return_and_unwinding() {
        let restored = Cell::new(0);
        {
            let _guard = Cursor(|| restored.set(restored.get() + 1));
        }
        assert_eq!(restored.get(), 1);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = Cursor(|| restored.set(restored.get() + 1));
            panic!("theme panic");
        }));
        assert!(result.is_err());
        assert_eq!(restored.get(), 2);
    }
}

use super::*;
use crate::{
    Confirm, Input, MultiSelect, Select,
    backend::{Event, Operation, PromptKind},
    theme::{MinimalTheme, ThemeDecorator},
};
use console::Key;
use std::{
    cell::Cell,
    collections::VecDeque,
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
};

struct ApplicationGuard {
    log: Rc<RefCell<Vec<String>>>,
    active: Rc<Cell<usize>>,
}
impl Drop for ApplicationGuard {
    fn drop(&mut self) {
        self.active.set(self.active.get() - 1);
        self.log.borrow_mut().push("release".into());
    }
}

#[derive(Clone, Copy)]
enum Failure {
    None,
    Hide,
    Write,
    Flush,
    Clear,
    Show,
}

struct Recording {
    log: Rc<RefCell<Vec<String>>>,
    active: Rc<Cell<usize>>,
    require_guard: bool,
    attended: bool,
    failure: Failure,
    read_error: bool,
    keys: RefCell<VecDeque<Key>>,
}
impl Recording {
    fn new(keys: impl IntoIterator<Item = Key>) -> Self {
        Self {
            log: Rc::new(RefCell::new(Vec::new())),
            active: Rc::new(Cell::new(0)),
            require_guard: true,
            attended: true,
            failure: Failure::None,
            read_error: false,
            keys: RefCell::new(keys.into_iter().collect()),
        }
    }
    fn check_guard(&self) {
        if self.require_guard {
            assert!(self.active.get() > 0);
        }
    }
    fn policy(&self) -> PromptSession<'_> {
        PromptSession::new(|| {
            self.log.borrow_mut().push("acquire".into());
            self.active.set(self.active.get() + 1);
            Ok::<_, &'static str>(ApplicationGuard {
                log: self.log.clone(),
                active: self.active.clone(),
            })
        })
    }
    fn formatted(&self) {
        self.check_guard();
        self.log.borrow_mut().push("format".into());
    }
}
impl Backend for Recording {
    fn attended(&self) -> bool {
        self.log.borrow_mut().push("attend".into());
        self.attended
    }
    fn size(&self) -> (u16, u16) {
        (24, 80)
    }
    fn read_event(&self) -> Result<Event> {
        self.check_guard();
        self.log.borrow_mut().push("read".into());
        if self.read_error {
            return Err(io::Error::other("primary read failure").into());
        }
        self.keys
            .borrow_mut()
            .pop_front()
            .map(Event::Key)
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "finite recording").into())
    }
    fn execute(&self, operation: Operation<'_>) -> Result<()> {
        self.check_guard();
        self.log.borrow_mut().push(format!("op:{operation:?}"));
        let fail = matches!(
            (self.failure, &operation),
            (Failure::Hide, Operation::Hide)
                | (
                    Failure::Write,
                    Operation::Write(_) | Operation::WriteLine(_)
                )
                | (Failure::Flush, Operation::Flush)
                | (Failure::Show, Operation::Show)
                | (Failure::Clear, Operation::Clear)
        ) || matches!((self.failure, &operation), (Failure::Clear, Operation::ClearLastLines(rows)) if *rows > 0);
        if fail {
            Err(io::Error::other("operation failure").into())
        } else {
            Ok(())
        }
    }
    fn begin_prompt(&self, kind: PromptKind) {
        self.log.borrow_mut().push(format!("begin:{kind:?}"));
    }
    fn end_prompt(&self) {
        self.log.borrow_mut().push("end".into());
    }
}

fn run(
    kind: PromptKind,
    backend: &Recording,
    policy: Option<&PromptSession<'_>>,
    report: bool,
) -> Result<()> {
    let base = MinimalTheme::new();
    let theme = ThemeDecorator::new(&base)
        .on_select_prompt(|base, writer, question| {
            backend.formatted();
            base.format_select_prompt(writer, question)
        })
        .on_multi_select_prompt(|base, writer, question| {
            backend.formatted();
            base.format_multi_select_prompt(writer, question)
        })
        .on_input_prompt(|base, writer, question, default| {
            backend.formatted();
            base.format_input_prompt(writer, question, default)
        })
        .on_confirm_prompt(|base, writer, question, default| {
            backend.formatted();
            base.format_confirm_prompt(writer, question, default)
        })
        .on_select_selection(|base, writer, question, answer| {
            backend.formatted();
            base.format_select_prompt_selection(writer, question, answer)
        })
        .on_multi_select_selection(|base, writer, question, answers| {
            backend.formatted();
            base.format_multi_select_prompt_selection(writer, question, answers)
        })
        .on_input_selection(|base, writer, question, answer| {
            backend.formatted();
            base.format_input_prompt_selection(writer, question, answer)
        })
        .on_confirm_selection(|base, writer, question, answer| {
            backend.formatted();
            base.format_confirm_prompt_selection(writer, question, answer)
        });
    match kind {
        PromptKind::Select => {
            let mut widget = Select::new()
                .with_theme(&theme)
                .with_prompt("Pick")
                .with_help("Context")
                .item_with_description(7, "Seven", "Detail")
                .report(report);
            if let Some(policy) = policy {
                widget = widget.prompt_session(policy);
            }
            widget.interact_backend(backend).map(|_| ())
        }
        PromptKind::MultiSelect => {
            let mut widget = MultiSelect::new()
                .with_theme(&theme)
                .with_prompt("Pick")
                .with_help("Context")
                .item_with_description(7, "Seven", "Detail")
                .defaults(&[0])
                .report(report);
            if let Some(policy) = policy {
                widget = widget.prompt_session(policy);
            }
            widget.interact_backend(backend).map(|_| ())
        }
        PromptKind::Input => {
            let mut widget = Input::with_theme(&theme)
                .with_prompt("Value")
                .with_help("Context")
                .default(7_u16)
                .report(report);
            if let Some(policy) = policy {
                widget = widget.prompt_session(policy);
            }
            widget.interact_backend(backend).map(|_| ())
        }
        PromptKind::Confirm => {
            let mut widget = Confirm::with_theme(&theme)
                .with_prompt("Continue")
                .with_help("Context")
                .default(false)
                .report(report);
            if let Some(policy) = policy {
                widget = widget.prompt_session(policy);
            }
            widget.run(backend, true).map(|_| ())
        }
    }
}

const KINDS: [PromptKind; 4] = [
    PromptKind::Select,
    PromptKind::MultiSelect,
    PromptKind::Input,
    PromptKind::Confirm,
];

#[test]
fn acquiring_during_an_active_factory_borrow_returns_an_actionable_error_instead_of_panicking() {
    let policy = PromptSession::new(|| Ok::<_, &'static str>(()));
    let held = policy.factory.borrow_mut();
    let result = policy.acquire();
    assert!(matches!(result, Err(Error::LifecycleAcquisition(_))));
    assert!(result.err().unwrap().to_string().contains("re-entered"));
    drop(held);
    assert!(policy.acquire().is_ok());
}

#[test]
fn each_widget_releases_once_after_every_formatting_and_terminal_cleanup_attempt() {
    for kind in KINDS {
        for report in [false, true] {
            for cancel in [false, true] {
                for failure in [
                    Failure::None,
                    Failure::Hide,
                    Failure::Write,
                    Failure::Flush,
                    Failure::Clear,
                    Failure::Show,
                ] {
                    let mut backend =
                        Recording::new([if cancel { Key::CtrlC } else { Key::Enter }]);
                    backend.failure = failure;
                    let policy = backend.policy();
                    let _ = run(kind, &backend, Some(&policy), report);
                    let log = backend.log.borrow();
                    assert_eq!(log.iter().filter(|entry| *entry == "acquire").count(), 1);
                    assert_eq!(log.iter().filter(|entry| *entry == "release").count(), 1);
                    let acquired = log.iter().position(|entry| entry == "acquire").unwrap();
                    let released = log.iter().position(|entry| entry == "release").unwrap();
                    assert!(
                        log.iter()
                            .enumerate()
                            .filter(|(_, entry)| entry.starts_with("op:")
                                || *entry == "format"
                                || *entry == "read")
                            .all(|(index, _)| acquired < index && index < released),
                        "{log:?}"
                    );
                    assert_eq!(log[released - 1], "op:Flush");
                    assert!(log[..released].iter().any(|entry| entry == "op:Show"));
                    assert_eq!(log.last().unwrap(), "end");
                    assert_eq!(backend.active.get(), 0);
                }
            }
        }
    }
}

#[test]
fn preflight_and_attendance_rejections_do_not_acquire_or_mutate_the_terminal() {
    for kind in KINDS {
        let mut backend = Recording::new([]);
        backend.attended = false;
        let policy = backend.policy();
        assert!(matches!(
            run(kind, &backend, Some(&policy), true),
            Err(Error::NotTerminal)
        ));
        assert_eq!(
            *backend.log.borrow(),
            [format!("begin:{kind:?}"), "attend".into(), "end".into()]
        );
    }
    let mut backend = Recording::new([]);
    backend.attended = false;
    let policy = backend.policy();
    assert!(matches!(
        Select::<()>::new()
            .prompt_session(&policy)
            .interact_backend(&backend),
        Err(Error::Empty)
    ));
    assert_eq!(*backend.log.borrow(), ["begin:Select", "end"]);
    backend.log.borrow_mut().clear();
    assert!(matches!(
        Input::new()
            .min_length(4)
            .max_length(3)
            .prompt_session(&policy)
            .interact_backend(&backend),
        Err(Error::InputConfiguration(_))
    ));
    assert_eq!(*backend.log.borrow(), ["begin:Input", "end"]);
    backend.log.borrow_mut().clear();
    assert!(matches!(
        MultiSelect::new()
            .item(1, "One")
            .min(2)
            .prompt_session(&policy)
            .interact_backend(&backend),
        Err(Error::Configuration(_))
    ));
    assert_eq!(*backend.log.borrow(), ["begin:MultiSelect", "end"]);
    backend.log.borrow_mut().clear();
    assert!(matches!(
        Select::new()
            .item_with_shortcut(1, "One", ' ')
            .prompt_session(&policy)
            .interact_backend(&backend),
        Err(Error::Configuration(_))
    ));
    assert_eq!(*backend.log.borrow(), ["begin:Select", "end"]);
}

#[test]
fn acquisition_failure_runs_no_widget_work_and_default_widgets_never_acquire() {
    for kind in KINDS {
        let backend = Recording::new([Key::Enter]);
        let policy = PromptSession::new(|| {
            backend.log.borrow_mut().push("acquire failed".into());
            Err::<(), _>("cannot pause")
        });
        let error = run(kind, &backend, Some(&policy), true).unwrap_err();
        assert!(matches!(error, Error::LifecycleAcquisition(_)));
        assert!(error.to_string().contains("cannot pause"));
        assert_eq!(
            *backend.log.borrow(),
            [
                format!("begin:{kind:?}"),
                "attend".into(),
                "acquire failed".into(),
                "end".into()
            ]
        );
        assert_eq!(backend.keys.borrow().len(), 1);
        let mut backend = Recording::new([Key::Enter]);
        backend.require_guard = false;
        let _unused = backend.policy();
        run(kind, &backend, None, true).unwrap();
        assert!(
            !backend
                .log
                .borrow()
                .iter()
                .any(|entry| entry == "acquire" || entry == "release")
        );
    }
}

#[test]
fn primary_interaction_errors_win_while_restoration_still_precedes_application_release() {
    let mut backend = Recording::new([]);
    backend.read_error = true;
    backend.failure = Failure::Clear;
    let policy = backend.policy();
    let error = run(PromptKind::Select, &backend, Some(&policy), true).unwrap_err();
    assert!(error.to_string().contains("primary read failure"));
    let log = backend.log.borrow();
    assert_eq!(log[log.len() - 2], "release");
    assert!(log.iter().any(|entry| entry == "op:Show"));
}

#[test]
fn application_resources_are_released_after_cleanup_on_initial_theme_panics() {
    let backend = Recording::new([]);
    let policy = backend.policy();
    let base = MinimalTheme::new();
    let theme = ThemeDecorator::new(&base).on_input_prompt(|_, _, _, _| {
        backend.formatted();
        panic!("initial input formatting")
    });
    assert!(
        catch_unwind(AssertUnwindSafe(|| Input::<String>::with_theme(&theme)
            .prompt_session(&policy)
            .interact_backend(&backend)))
        .is_err()
    );
    let log = backend.log.borrow();
    let release = log.iter().position(|entry| entry == "release").unwrap();
    assert_eq!(log[release - 1], "op:Flush");
    assert!(log[..release].iter().any(|entry| entry == "op:Reset"));
    assert_eq!(backend.active.get(), 0);
}

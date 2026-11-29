#![cfg(feature = "testing")]

use choisir::{
    Confirm, Error, Input, MultiSelect, PromptSession, Select,
    testing::{Dimensions, Key, OperationKind, ScriptSession, ScriptStep},
    theme::{MinimalTheme, ThemeDecorator},
};
use std::{
    cell::{Cell, RefCell},
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
};

#[derive(Default)]
struct Manager {
    depth: Cell<usize>,
    acquired: Cell<usize>,
    released: Cell<usize>,
}
struct Pause<'a>(&'a Manager);
impl Manager {
    fn pause(&self) -> Result<Pause<'_>, &'static str> {
        self.depth.set(self.depth.get() + 1);
        self.acquired.set(self.acquired.get() + 1);
        Ok(Pause(self))
    }
}
impl Drop for Pause<'_> {
    fn drop(&mut self) {
        self.0.depth.set(self.0.depth.get() - 1);
        self.0.released.set(self.0.released.get() + 1);
    }
}

#[test]
fn a_shared_policy_handles_all_widgets_and_borrowed_values_without_changing_results() {
    struct Borrowed<'a>(&'a str);
    let label = String::from("owned reference");
    let manager = Manager::default();
    let prompts = PromptSession::new(|| manager.pause());
    let mut script = ScriptSession::new([
        Key::Enter,
        Key::Char(' '),
        Key::Enter,
        Key::Enter,
        Key::Char('y'),
    ]);
    let value = Select::new()
        .prompt_session(&prompts)
        .item(Borrowed(&label), "Value")
        .interact_with_session(&mut script)
        .unwrap();
    assert_eq!(value.0, label);
    let values = MultiSelect::new()
        .prompt_session(&prompts)
        .item(Borrowed(&label), "Value")
        .interact_with_session(&mut script)
        .unwrap();
    assert_eq!(values[0].0, label);
    let value: u16 = Input::new()
        .prompt_session(&prompts)
        .default(7)
        .interact_with_session(&mut script)
        .unwrap();
    assert_eq!(value, 7);
    let confirm = Confirm::new().prompt_session(&prompts).clone();
    assert!(confirm.interact_with_session(&mut script).unwrap());
    script.assert_finished().unwrap();
    assert_eq!(
        (
            manager.acquired.get(),
            manager.released.get(),
            manager.depth.get()
        ),
        (4, 4, 0)
    );
}

#[test]
fn acquisition_errors_preserve_unread_scripts_and_roll_back_before_a_successful_retry() {
    let manager = Manager::default();
    let attempts = Cell::new(0);
    let message = String::from("cannot clear progress");
    let prompts = PromptSession::new(|| {
        attempts.set(attempts.get() + 1);
        let guard = manager.pause()?;
        if attempts.get() == 1 {
            return Err(message.as_str());
        }
        Ok(guard)
    });
    let mut script = ScriptSession::new([Key::Enter]);
    let error = Select::new()
        .prompt_session(&prompts)
        .item(1, "One")
        .interact_with_session(&mut script)
        .unwrap_err();
    assert!(matches!(error, Error::LifecycleAcquisition(_)));
    assert!(error.to_string().contains(&message));
    assert_eq!(
        miette::Diagnostic::code(&error).unwrap().to_string(),
        "choisir::lifecycle::acquire"
    );
    assert_eq!(manager.depth.get(), 0);
    assert_eq!(script.remaining_steps(), 1);
    assert!(
        script.transcript()[0].frames().is_empty()
            && script.transcript()[0].operations().is_empty()
    );
    assert_eq!(
        Select::new()
            .prompt_session(&prompts)
            .item(1, "One")
            .interact_with_session(&mut script)
            .unwrap(),
        1
    );
    assert_eq!((manager.acquired.get(), manager.released.get()), (2, 2));
}

#[test]
fn acquisition_panics_roll_back_and_do_not_poison_the_shared_factory() {
    let manager = Manager::default();
    let attempts = Cell::new(0);
    let prompts = PromptSession::new(|| {
        let guard = manager.pause()?;
        attempts.set(attempts.get() + 1);
        assert!(attempts.get() != 1, "partial acquisition panic");
        Ok::<_, &'static str>(guard)
    });
    let mut script = ScriptSession::new([Key::Enter]);
    assert!(
        catch_unwind(AssertUnwindSafe(|| Input::new()
            .default(7_u16)
            .prompt_session(&prompts)
            .interact_with_session(&mut script)))
        .is_err()
    );
    assert_eq!(manager.depth.get(), 0);
    assert!(script.transcript()[0].operations().is_empty());
    assert_eq!(script.remaining_steps(), 1);
    assert_eq!(
        Input::new()
            .default(7_u16)
            .prompt_session(&prompts)
            .interact_with_session(&mut script)
            .unwrap(),
        7
    );
    assert_eq!(manager.released.get(), 2);
}

#[test]
fn validation_redraws_resizes_and_cancel_hold_one_guard_until_the_interaction_finishes() {
    let manager = Manager::default();
    let prompts = PromptSession::new(|| manager.pause());
    let validations = Cell::new(0);
    let base = MinimalTheme::new();
    let theme = ThemeDecorator::new(&base)
        .on_input_prompt(|base, writer, question, default| {
            assert_eq!(manager.depth.get(), 1);
            base.format_input_prompt(writer, question, default)
        })
        .on_input_selection(|base, writer, question, answer| {
            assert_eq!(manager.depth.get(), 1);
            base.format_input_prompt_selection(writer, question, answer)
        });
    let mut script = ScriptSession::from_steps([
        Key::Enter.into(),
        ScriptStep::Resize(Dimensions::new(12, 40).unwrap()),
        Key::Enter.into(),
    ]);
    let value = Input::with_theme(&theme)
        .default(7_u16)
        .prompt_session(&prompts)
        .validate_with(|_: &u16| {
            assert_eq!(manager.depth.get(), 1);
            validations.set(validations.get() + 1);
            if validations.get() == 1 {
                Err("Retry")
            } else {
                Ok(())
            }
        })
        .interact_with_session(&mut script)
        .unwrap();
    assert_eq!(value, 7);
    assert_eq!(
        (
            manager.acquired.get(),
            manager.released.get(),
            validations.get()
        ),
        (1, 1, 2)
    );
    let mut script = ScriptSession::new([Key::CtrlC]);
    assert_eq!(
        Input::<String>::new()
            .prompt_session(&prompts)
            .interact_with_session_opt(&mut script)
            .unwrap(),
        None
    );
    assert_eq!(manager.depth.get(), 0);
    let mut script = ScriptSession::new([]);
    assert!(matches!(
        Confirm::new()
            .prompt_session(&prompts)
            .interact_with_session(&mut script),
        Err(Error::ScriptExhausted)
    ));
    assert_eq!(
        (
            manager.acquired.get(),
            manager.released.get(),
            manager.depth.get()
        ),
        (3, 3, 0)
    );
}

#[test]
fn nested_prompts_reacquire_the_same_policy_after_the_factory_borrow_has_ended() {
    let manager = Manager::default();
    let prompts = PromptSession::new(|| manager.pause());
    let inner = RefCell::new(ScriptSession::new([Key::Enter]));
    let base = MinimalTheme::new();
    let inner_theme =
        ThemeDecorator::new(&base).on_confirm_prompt(|base, writer, question, default| {
            assert_eq!(manager.depth.get(), 2);
            base.format_confirm_prompt(writer, question, default)
        });
    let mut outer = ScriptSession::new([Key::Enter]);
    let result = Input::new()
        .with_initial_text("outer")
        .prompt_session(&prompts)
        .validate_with(|_: &String| {
            assert_eq!(manager.depth.get(), 1);
            assert!(
                Confirm::with_theme(&inner_theme)
                    .prompt_session(&prompts)
                    .default(true)
                    .interact_with_session(&mut inner.borrow_mut())
                    .unwrap()
            );
            assert_eq!(manager.depth.get(), 1);
            Ok::<_, &'static str>(())
        })
        .interact_with_session(&mut outer)
        .unwrap();
    assert_eq!(result, "outer");
    assert_eq!(
        (
            manager.acquired.get(),
            manager.released.get(),
            manager.depth.get()
        ),
        (2, 2, 0)
    );
    inner.borrow().assert_finished().unwrap();
    outer.assert_finished().unwrap();
}

#[test]
fn owning_guards_and_mutable_non_clone_factories_need_no_send_sync_or_static_resources() {
    struct Capture {
        count: usize,
        manager: Rc<Manager>,
    }
    struct Owning(Rc<Manager>);
    impl Drop for Owning {
        fn drop(&mut self) {
            self.0.depth.set(self.0.depth.get() - 1);
            self.0.released.set(self.0.released.get() + 1);
        }
    }
    let manager = Rc::new(Manager::default());
    let mut capture = Capture {
        count: 0,
        manager: manager.clone(),
    };
    let prompts = PromptSession::new(move || {
        capture.count += 1;
        capture.manager.acquired.set(capture.count);
        capture.manager.depth.set(capture.manager.depth.get() + 1);
        Ok::<_, &'static str>(Owning(capture.manager.clone()))
    });
    for _ in 0..2 {
        let mut script = ScriptSession::new([Key::Enter]);
        Select::new()
            .prompt_session(&prompts)
            .item(1, "One")
            .interact_with_session(&mut script)
            .unwrap();
    }
    assert_eq!(
        (
            manager.acquired.get(),
            manager.released.get(),
            manager.depth.get()
        ),
        (2, 2, 0)
    );
}

#[test]
fn theme_and_terminal_failures_still_release_the_application_guard() {
    for kind in [
        OperationKind::Hide,
        OperationKind::WriteLine,
        OperationKind::ClearLastLines,
        OperationKind::Show,
    ] {
        let manager = Manager::default();
        let prompts = PromptSession::new(|| manager.pause());
        let mut script = ScriptSession::new([Key::Enter]);
        script
            .fail_operation(kind, 1, io::Error::other("injected failure"))
            .unwrap();
        let _ = Select::new()
            .prompt_session(&prompts)
            .item(1, "One")
            .interact_with_session(&mut script);
        assert_eq!(
            (
                manager.acquired.get(),
                manager.released.get(),
                manager.depth.get()
            ),
            (1, 1, 0)
        );
    }
    for panic in [false, true] {
        let manager = Manager::default();
        let prompts = PromptSession::new(|| manager.pause());
        let base = MinimalTheme::new();
        let theme = ThemeDecorator::new(&base).on_select_selection(|_, _, _, _| {
            assert_eq!(manager.depth.get(), 1);
            assert!(!panic, "summary panic");
            Err(std::fmt::Error)
        });
        let mut script = ScriptSession::new([Key::Enter]);
        let result = catch_unwind(AssertUnwindSafe(|| {
            Select::new()
                .with_theme(&theme)
                .prompt_session(&prompts)
                .item(1, "One")
                .interact_with_session(&mut script)
        }));
        if panic {
            assert!(result.is_err());
        } else {
            assert!(matches!(result.unwrap(), Err(Error::Theme(_))));
        }
        assert_eq!(
            (
                manager.acquired.get(),
                manager.released.get(),
                manager.depth.get()
            ),
            (1, 1, 0)
        );
    }
    let manager = Manager::default();
    let prompts = PromptSession::new(|| manager.pause());
    let mut script = ScriptSession::new([Key::Enter]);
    let result = catch_unwind(AssertUnwindSafe(|| {
        Input::new()
            .default("value".to_owned())
            .prompt_session(&prompts)
            .validate_with(|_: &String| -> Result<(), &'static str> {
                assert_eq!(manager.depth.get(), 1);
                panic!("validation panic");
            })
            .interact_with_session(&mut script)
    }));
    assert!(result.is_err());
    assert_eq!(
        (
            manager.acquired.get(),
            manager.released.get(),
            manager.depth.get()
        ),
        (1, 1, 0)
    );
}

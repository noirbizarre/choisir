use super::*;
use dialoguer::theme::Theme;
use std::{
    cell::{Cell, RefCell},
    fmt,
    rc::Rc,
};

#[derive(Default)]
struct Sentinel {
    calls: RefCell<Vec<&'static str>>,
}

// This independent inventory makes inherited trait defaults observably different from exact forwarding.
macro_rules! sentinel {
    ($( $(#[$attr:meta])* $hook:ident ( $( $arg:ident : $ty:ty ),* ); )*) => {
        impl Theme for Sentinel {
            $( $(#[$attr])* fn $hook(&self, writer: &mut dyn fmt::Write, $($arg: $ty),*) -> fmt::Result {
                self.calls.borrow_mut().push(stringify!($hook));
                write!(writer, "{}:{:?}", stringify!($hook), ($($arg,)*))
            } )*
            #[cfg(feature = "dialoguer-fuzzy-select")]
            fn format_fuzzy_select_prompt_item(&self, writer: &mut dyn fmt::Write, text: &str, active: bool, highlight: bool, matcher: &fuzzy_matcher::skim::SkimMatcherV2, query: &str) -> fmt::Result {
                self.calls.borrow_mut().push("format_fuzzy_select_prompt_item");
                write!(writer, "fuzzy_item:{text}:{active}:{highlight}:{matcher:p}:{query}")
            }
        }
    };
}

sentinel! {
    format_prompt(prompt: &str);
    format_error(error: &str);
    format_confirm_prompt(prompt: &str, default: Option<bool>);
    format_confirm_prompt_selection(prompt: &str, selection: Option<bool>);
    format_input_prompt(prompt: &str, default: Option<&str>);
    format_input_prompt_selection(prompt: &str, selection: &str);
    format_select_prompt(prompt: &str);
    format_select_prompt_selection(prompt: &str, selection: &str);
    format_multi_select_prompt(prompt: &str);
    format_sort_prompt(prompt: &str);
    format_multi_select_prompt_selection(prompt: &str, selections: &[&str]);
    format_sort_prompt_selection(prompt: &str, selections: &[&str]);
    format_select_prompt_item(text: &str, active: bool);
    format_multi_select_prompt_item(text: &str, checked: bool, active: bool);
    format_sort_prompt_item(text: &str, picked: bool, active: bool);
    #[cfg(feature = "dialoguer-password")]
    format_password_prompt(prompt: &str);
    #[cfg(feature = "dialoguer-password")]
    format_password_prompt_selection(prompt: &str);
    #[cfg(feature = "dialoguer-fuzzy-select")]
    format_fuzzy_select_prompt(prompt: &str, search_term: &str, bytes_pos: usize);
}

fn core_output(theme: &dyn Theme) -> Vec<String> {
    let mut outputs = Vec::new();
    macro_rules! call {
        ($hook:ident($($arg:expr),*)) => {{
            let mut writer = String::from("existing|");
            theme.$hook(&mut writer, $($arg),*).unwrap();
            outputs.push(writer);
        }};
    }
    call!(format_prompt(" question "));
    call!(format_error("problem"));
    call!(format_select_prompt("select"));
    call!(format_multi_select_prompt("multi"));
    call!(format_sort_prompt("sort"));
    call!(format_input_prompt_selection("input", " answer "));
    call!(format_select_prompt_selection("select", "selection"));
    for default in [None, Some(""), Some(" hint ")] {
        call!(format_input_prompt("input", default));
    }
    for answer in [None, Some(false), Some(true)] {
        call!(format_confirm_prompt("confirm", answer));
        call!(format_confirm_prompt_selection("confirm", answer));
    }
    for values in [&[][..], &["one", " two "][..]] {
        call!(format_multi_select_prompt_selection("multi", values));
        call!(format_sort_prompt_selection("sort", values));
    }
    for active in [false, true] {
        call!(format_select_prompt_item("\x1b[33mlabel\x1b[0m", active));
        for checked in [false, true] {
            call!(format_multi_select_prompt_item(
                "multi label",
                checked,
                active
            ));
            call!(format_sort_prompt_item("sort label", checked, active));
        }
    }
    outputs
}

#[test]
fn every_core_hook_forwards_to_its_exact_base_method_with_unchanged_arguments_and_writer() {
    let base = Sentinel::default();
    let expected = core_output(&base);
    let expected_calls = base.calls.replace(Vec::new());
    assert_eq!(
        expected_calls
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        15
    );
    let actual = core_output(&ThemeDecorator::new(&base));
    assert_eq!(actual, expected);
    assert_eq!(*base.calls.borrow(), expected_calls);
}

#[test]
fn focused_overrides_replace_only_their_hook_and_can_borrow_non_send_state() {
    let base = Sentinel::default();
    let suffix = String::from("borrowed");
    let calls = Rc::new(Cell::new(0));
    let decorator = ThemeDecorator::new(&base)
        .on_prompt(|_, _, _| panic!("replaced override must not run"))
        .on_prompt(|_, writer, question| {
            calls.set(calls.get() + 1);
            write!(writer, "{question}:{suffix}")
        })
        .on_input_prompt(|base, writer, question, hint| {
            base.format_input_prompt(writer, question, hint)
        })
        .on_multi_select_selection(|base, writer, question, values| {
            base.format_multi_select_prompt_selection(writer, question, values)
        });
    let mut output = String::new();
    decorator.format_prompt(&mut output, "Q").unwrap();
    assert_eq!(output, "Q:borrowed");
    assert_eq!(calls.get(), 1);
    output.clear();
    decorator.format_select_prompt(&mut output, "Q").unwrap();
    assert!(output.starts_with("format_select_prompt:"));
    assert_eq!(calls.get(), 1);
    decorator
        .format_input_prompt(&mut output, "Q", Some("hint"))
        .unwrap();
    decorator
        .format_multi_select_prompt_selection(&mut output, "Q", &["a", "b"])
        .unwrap();
    assert_eq!(
        *base.calls.borrow(),
        [
            "format_select_prompt",
            "format_input_prompt",
            "format_multi_select_prompt_selection"
        ]
    );
}

#[test]
fn nested_overrides_delegate_to_the_immediate_base_without_recursion_or_error_fallback() {
    let base = Sentinel::default();
    let inner = ThemeDecorator::new(&base).on_select_item(|base, writer, text, active| {
        writer.write_str("inner|")?;
        base.format_select_prompt_item(writer, text, active)
    });
    let outer = ThemeDecorator::new(&inner).on_select_item(|base, writer, text, active| {
        writer.write_str("outer|")?;
        base.format_select_prompt_item(writer, text, active)
    });
    let mut output = String::from("existing|");
    outer
        .format_select_prompt_item(&mut output, "item", true)
        .unwrap();
    assert!(output.starts_with("existing|outer|inner|format_select_prompt_item:"));
    assert_eq!(*base.calls.borrow(), ["format_select_prompt_item"]);
    let failing = ThemeDecorator::new(&base).on_select_item(|_, _, _, _| Err(fmt::Error));
    assert!(
        failing
            .format_select_prompt_item(&mut output, "ignored", false)
            .is_err()
    );
    assert_eq!(base.calls.borrow().len(), 1);
    let forwarding = ThemeDecorator::new(&failing);
    assert!(
        forwarding
            .format_select_prompt_item(&mut output, "ignored", false)
            .is_err()
    );
    struct BrokenWriter;
    impl fmt::Write for BrokenWriter {
        fn write_str(&mut self, _: &str) -> fmt::Result {
            Err(fmt::Error)
        }
    }
    assert!(
        ThemeDecorator::new(&base)
            .format_prompt(&mut BrokenWriter, "Q")
            .is_err()
    );
}

#[cfg(feature = "dialoguer-password")]
#[test]
fn password_compatibility_forwards_both_optional_hooks_and_supports_focused_overrides() {
    let base = Sentinel::default();
    let decorator = ThemeDecorator::new(&base);
    for accepted in [false, true] {
        let mut expected = String::new();
        let mut actual = String::new();
        if accepted {
            base.format_password_prompt_selection(&mut expected, "Q")
                .unwrap();
            decorator
                .format_password_prompt_selection(&mut actual, "Q")
                .unwrap();
        } else {
            base.format_password_prompt(&mut expected, "Q").unwrap();
            decorator.format_password_prompt(&mut actual, "Q").unwrap();
        }
        assert_eq!(actual, expected);
    }
    let decorator = decorator
        .on_password_prompt(|base, writer, text| base.format_password_prompt(writer, text))
        .on_password_selection(|base, writer, text| {
            base.format_password_prompt_selection(writer, text)
        });
    decorator
        .format_password_prompt(&mut String::new(), "Q")
        .unwrap();
    decorator
        .format_password_prompt_selection(&mut String::new(), "Q")
        .unwrap();
}

#[cfg(feature = "dialoguer-fuzzy-select")]
#[test]
fn fuzzy_compatibility_preserves_matcher_identity_query_cursor_and_flags() {
    let base = Sentinel::default();
    let matcher = fuzzy_matcher::skim::SkimMatcherV2::default();
    let decorator = ThemeDecorator::new(&base)
        .on_fuzzy_select_prompt(|base, writer, prompt, query, cursor| {
            base.format_fuzzy_select_prompt(writer, prompt, query, cursor)
        })
        .on_fuzzy_select_item(|base, writer, text, active, highlight, supplied, query| {
            assert!(std::ptr::eq(supplied, &matcher));
            base.format_fuzzy_select_prompt_item(writer, text, active, highlight, supplied, query)
        });
    let mut expected = String::new();
    let mut actual = String::new();
    base.format_fuzzy_select_prompt(&mut expected, "Q", "é", 2)
        .unwrap();
    decorator
        .format_fuzzy_select_prompt(&mut actual, "Q", "é", 2)
        .unwrap();
    assert_eq!(actual, expected);
    for active in [false, true] {
        for highlight in [false, true] {
            expected.clear();
            actual.clear();
            base.format_fuzzy_select_prompt_item(
                &mut expected,
                "label",
                active,
                highlight,
                &matcher,
                "ab",
            )
            .unwrap();
            decorator
                .format_fuzzy_select_prompt_item(
                    &mut actual,
                    "label",
                    active,
                    highlight,
                    &matcher,
                    "ab",
                )
                .unwrap();
            assert_eq!(actual, expected);
            actual.clear();
            ThemeDecorator::new(&base)
                .format_fuzzy_select_prompt_item(
                    &mut actual,
                    "label",
                    active,
                    highlight,
                    &matcher,
                    "ab",
                )
                .unwrap();
            assert_eq!(actual, expected);
        }
    }
    expected.clear();
    actual.clear();
    base.format_fuzzy_select_prompt(&mut expected, "Q", "é", 2)
        .unwrap();
    ThemeDecorator::new(&base)
        .format_fuzzy_select_prompt(&mut actual, "Q", "é", 2)
        .unwrap();
    assert_eq!(actual, expected);
}

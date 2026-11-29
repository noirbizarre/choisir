use choisir::{Confirm, CounterPosition, Error, Input, MultiSelect, SearchMode, Select};
use dialoguer::theme::Theme;

#[test]
fn confirmation_placement_is_configurable_and_defaults_to_inline() {
    use choisir::{ConfirmPosition, PromptLayout};
    assert_eq!(
        PromptLayout::default().confirm_position,
        ConfirmPosition::Inline
    );
    assert_eq!(
        PromptLayout::legacy().confirm_position,
        ConfirmPosition::Inline
    );
    let _ = Confirm::new()
        .with_prompt("Question")
        .layout(PromptLayout {
            confirm_position: ConfirmPosition::Below,
            ..Default::default()
        })
        .clone();
}

struct CustomTheme;
impl Theme for CustomTheme {}
struct OwnedValue;

#[test]
fn lifecycle_builders_borrow_a_local_policy_without_requiring_clone_send_or_static_guards() {
    struct OnDrop<'a>(&'a std::cell::Cell<usize>);
    impl Drop for OnDrop<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let releases = std::cell::Cell::new(0);
    let prompts = choisir::PromptSession::new(|| Ok::<_, &'static str>(OnDrop(&releases)));
    let _ = Select::new()
        .item(OwnedValue, "Owned")
        .prompt_session(&prompts);
    let _ = MultiSelect::new()
        .item(OwnedValue, "Owned")
        .prompt_session(&prompts);
    let _ = Input::<String>::new().prompt_session(&prompts);
    let _ = Confirm::new().prompt_session(&prompts).clone();
    assert_eq!(releases.get(), 0);
}

#[test]
fn display_callbacks_and_decorators_borrow_local_state_without_constraining_values() {
    use choisir::theme::{DisplayRole, MinimalTheme, ThemeDecorator};
    let home = String::from("/home/demo");
    let display = |role, text: &str| match role {
        DisplayRole::Question
        | DisplayRole::OptionLabel
        | DisplayRole::DefaultPreview
        | DisplayRole::AcceptedAnswer => text.replace(&home, "~"),
        _ => text.to_owned(),
    };
    let base = MinimalTheme::new();
    let theme = ThemeDecorator::new(&base).on_select_item(|base, writer, text, active| {
        base.format_select_prompt_item(writer, text, active)
    });
    let _ = Select::new()
        .item(OwnedValue, "Owned")
        .with_theme(&theme)
        .display_text(&display);
    let _ = MultiSelect::new()
        .item(OwnedValue, "Owned")
        .display_text(&display);
    let _ = Input::<String>::new().display_text(&display);
    let _ = Confirm::new().display_text(&display).clone();
    let _ = <Confirm<'_> as Default>::default().display_text(&display);
    #[cfg(feature = "dialoguer-password")]
    let _ = dialoguer::Password::with_theme(&theme).with_prompt("Password");
    #[cfg(feature = "dialoguer-fuzzy-select")]
    let _ = dialoguer::FuzzySelect::with_theme(&theme).item("Choice");
}

#[test]
fn selection_reporting_builders_preserve_unconstrained_values_and_all_interaction_signatures() {
    type OptionalMany = choisir::Result<Option<Vec<OwnedValue>>>;
    let _ = Select::new()
        .item(OwnedValue, "Owned")
        .report(false)
        .report(true);
    let _ = MultiSelect::new()
        .item(OwnedValue, "Owned")
        .report(false)
        .report(true);
    let _: fn(Select<'static, OwnedValue>) -> choisir::Result<OwnedValue> = Select::interact;
    let _: fn(Select<'static, OwnedValue>) -> choisir::Result<Option<OwnedValue>> =
        Select::interact_opt;
    let _: fn(Select<'static, OwnedValue>, &console::Term) -> choisir::Result<OwnedValue> =
        Select::interact_on;
    let _: fn(Select<'static, OwnedValue>, &console::Term) -> choisir::Result<Option<OwnedValue>> =
        Select::interact_on_opt;
    let _: fn(MultiSelect<'static, OwnedValue>) -> choisir::Result<Vec<OwnedValue>> =
        MultiSelect::interact;
    let _: fn(MultiSelect<'static, OwnedValue>) -> OptionalMany = MultiSelect::interact_opt;
    let _: fn(
        MultiSelect<'static, OwnedValue>,
        &console::Term,
    ) -> choisir::Result<Vec<OwnedValue>> = MultiSelect::interact_on;
    let _: fn(MultiSelect<'static, OwnedValue>, &console::Term) -> OptionalMany =
        MultiSelect::interact_on_opt;
}

#[test]
fn advanced_selection_builders_keep_owned_values_unconstrained_and_features_independent() {
    use choisir::{SearchFields, SelectItem};
    let _ = Select::new()
        .choice(
            SelectItem::new(OwnedValue, "Same")
                .with_description("Detail")
                .shortcut('d'),
        )
        .choices([SelectItem::new(OwnedValue, "Same")])
        .item_with_shortcut(OwnedValue, "Other", 'o')
        .vim_navigation(true)
        .page_navigation(true);
    let _ = Select::new()
        .items::<&str>([(OwnedValue, "Original tuple API")])
        .search_fields(SearchFields::Description);
    let _ = MultiSelect::new()
        .item(OwnedValue, "Item")
        .vim_navigation(true)
        .page_navigation(true)
        .search_fields(SearchFields::LabelAndDescription)
        .search(SearchMode::Typeahead);
    assert_eq!(SearchFields::default(), SearchFields::Label);
}

#[test]
fn associated_shortcut_conflicts_fail_before_any_terminal_interaction() {
    for widget in [
        Select::new()
            .item_with_shortcut(OwnedValue, "One", 'd')
            .item_with_shortcut(OwnedValue, "Two", 'D'),
        Select::new()
            .item_with_shortcut(OwnedValue, "One", 'd')
            .shortcuts(&[('D', 0)]),
        Select::new().item_with_shortcut(OwnedValue, "One", ' '),
        Select::new().item_with_shortcut(OwnedValue, "One", '\t'),
        Select::new().item_with_shortcut(OwnedValue, "One", 'é'),
        Select::new()
            .item_with_shortcut(OwnedValue, "One", 'd')
            .search(SearchMode::Typeahead),
        Select::new()
            .item_with_shortcut(OwnedValue, "One", 'J')
            .vim_navigation(true),
        Select::new()
            .item(OwnedValue, "One")
            .shortcuts(&[('k', 0)])
            .vim_navigation(true),
    ] {
        assert!(matches!(
            widget.interact_on_opt(&console::Term::stdout()),
            Err(Error::Configuration(_))
        ));
    }
}

#[test]
fn input_constraints_and_optional_counters_are_available_without_regex() {
    use choisir::{ContextPosition, CounterPosition, Input, PromptLayout};
    let _ = Input::new()
        .min_length(3)
        .max_length(20)
        .counter(CounterPosition::Footer)
        .layout(PromptLayout {
            constraint_hints_position: ContextPosition::Below,
            ..Default::default()
        });
    let _ = Input::new()
        .min_value(1024_u16)
        .max_value(65535)
        .default(8080);
    let error = Input::new()
        .min_length(4)
        .max_length(3)
        .interact_on_opt(&console::Term::stdout())
        .unwrap_err();
    assert!(matches!(error, Error::InputConfiguration(_)));
    assert_eq!(
        miette::Diagnostic::code(&error).unwrap().to_string(),
        "choisir::input::configuration"
    );
}

#[cfg(feature = "regex")]
#[test]
fn whole_string_patterns_are_available_with_the_regex_feature() {
    let _ = Input::new()
        .min_length(3)
        .pattern("[a-z][a-z0-9-]*")
        .max_length(20);
    assert!(matches!(
        Input::new()
            .pattern("[")
            .interact_on_opt(&console::Term::stdout()),
        Err(Error::InputConfiguration(_))
    ));
}

#[test]
fn input_exposes_typed_optional_and_dialoguer_text_alias_signatures() {
    let theme = choisir::theme::MinimalTheme::default();
    let attempts = std::cell::Cell::new(0);
    let _ = Input::with_theme(&theme)
        .with_prompt("Port")
        .with_help("A local TCP port")
        .default(8080_u16)
        .with_initial_text("8081")
        .allow_empty(false)
        .show_default(false)
        .report(false)
        .layout(choisir::PromptLayout {
            input_position: choisir::InputPosition::Below,
            input_default_display: choisir::DefaultDisplay::Hint,
            ..Default::default()
        })
        .validate_with(|_: &u16| {
            attempts.set(attempts.get() + 1);
            Ok::<(), &'static str>(())
        });
    let _: fn(Input<'static, u16>) -> choisir::Result<u16> = Input::interact;
    let _: fn(Input<'static, u16>) -> choisir::Result<Option<u16>> = Input::interact_opt;
    let _: fn(Input<'static, u16>, &console::Term) -> choisir::Result<u16> = Input::interact_on;
    let _: fn(Input<'static, u16>, &console::Term) -> choisir::Result<Option<u16>> =
        Input::interact_on_opt;
    let _: fn(Input<'static, u16>) -> choisir::Result<u16> = Input::interact_text;
    let _: fn(Input<'static, u16>, &console::Term) -> choisir::Result<u16> =
        Input::interact_text_on;
    let _ = <Input<'static, String> as Default>::default();
}

#[test]
fn shared_prompt_layout_builders_accept_owned_values_and_cloneable_confirmations() {
    use choisir::{ContextPosition, DescriptionPosition, HeadingOverflow, PromptLayout};
    let layout = PromptLayout {
        help_position: ContextPosition::Below,
        keybindings_position: ContextPosition::Hidden,
        help_separator: " | ".into(),
        heading_overflow: HeadingOverflow::Wrap,
        description_position: DescriptionPosition::Inline,
        description_style: console::Style::new().for_stderr().dim(),
        description_separator: " :: ".into(),
        ..Default::default()
    };
    let _ = Select::new()
        .with_prompt("Package")
        .with_help("Context")
        .layout(layout.clone())
        .item(OwnedValue, "One");
    let _ = MultiSelect::new()
        .with_prompt("Package")
        .with_help("Context")
        .layout(layout.clone())
        .item(OwnedValue, "One");
    let _ = Confirm::new()
        .with_prompt("Continue?")
        .with_help("Context")
        .layout(layout)
        .clone();
}

#[test]
fn confirm_supports_dialoguer_style_builders_and_boolean_interaction_signatures() {
    let theme = choisir::theme::MinimalTheme::default();
    let confirm = Confirm::with_theme(&theme)
        .with_prompt("Continue?")
        .default(false)
        .report(false)
        .show_default(false)
        .wait_for_newline(true);
    let _ = confirm.clone();
    let _: fn(Confirm<'static>) -> choisir::Result<bool> = Confirm::interact;
    let _: fn(Confirm<'static>) -> choisir::Result<Option<bool>> = Confirm::interact_opt;
    let _: fn(Confirm<'static>, &console::Term) -> choisir::Result<bool> = Confirm::interact_on;
    let _: fn(Confirm<'static>, &console::Term) -> choisir::Result<Option<bool>> =
        Confirm::interact_on_opt;
    let _ = <Confirm<'static> as Default>::default();
}

#[test]
fn minimal_theme_is_configurable_and_implements_dialoguers_existing_trait() {
    let theme = choisir::theme::MinimalTheme {
        focus_style: console::Style::new().for_stderr().cyan(),
        ..Default::default()
    };
    let compatible: &dyn Theme = &theme;
    let _ = Select::new().with_theme(compatible).item(OwnedValue, "One");
    let _ = MultiSelect::new()
        .with_theme(compatible)
        .item(OwnedValue, "One");
}

#[test]
fn public_builders_accept_values_without_clone_or_display() {
    let theme = CustomTheme;
    let _ = Select::new()
        .with_theme(&theme)
        .with_prompt("Pick")
        .item(OwnedValue, "Label")
        .item_with_description(OwnedValue, "Another", "Description")
        .default(1)
        .search(SearchMode::Typeahead);
    let _ = MultiSelect::new()
        .with_theme(&theme)
        .items([(OwnedValue, "One"), (OwnedValue, "Two")])
        .defaults(&[0])
        .min(1)
        .counter(CounterPosition::Prompt)
        .max(2);
    assert_eq!(CounterPosition::default(), CounterPosition::None);
}

#[test]
fn empty_widgets_fail_without_opening_a_terminal() {
    assert!(matches!(Select::<()>::new().interact(), Err(Error::Empty)));
    assert!(matches!(
        MultiSelect::<()>::new().interact_opt(),
        Err(Error::Empty)
    ));
}

#[test]
fn invalid_defaults_fail_before_terminal_attendance_checks() {
    assert!(matches!(
        Select::new().item(1, "One").default(3).interact(),
        Err(Error::Configuration(_))
    ));
    assert!(matches!(
        MultiSelect::new().item(1, "One").defaults(&[3]).interact(),
        Err(Error::Configuration(_))
    ));
}

#[test]
fn invalid_shortcuts_fail_before_terminal_interaction() {
    assert!(matches!(
        Select::new()
            .item(OwnedValue, "One")
            .inline()
            .shortcuts(&[('y', 1)])
            .interact(),
        Err(Error::Configuration(_))
    ));
    assert!(matches!(
        Select::new()
            .item(OwnedValue, "One")
            .shortcuts(&[('y', 0)])
            .search(SearchMode::Typeahead)
            .interact(),
        Err(Error::Configuration(_))
    ));
}

#[test]
fn impossible_limits_and_excessive_preselection_have_actionable_errors() {
    let error = MultiSelect::new()
        .item(1, "One")
        .min(2)
        .interact()
        .unwrap_err();
    assert!(matches!(error, Error::Configuration(_)));
    assert!(miette::Diagnostic::help(&error).is_some());
    assert!(matches!(
        MultiSelect::new()
            .item(1, "One")
            .defaults(&[0])
            .max(0)
            .interact(),
        Err(Error::Configuration(_))
    ));
}

#[test]
fn unattended_terminals_are_rejected_instead_of_spinning() {
    let term = console::Term::stdout();
    // This also remains safe when the test suite is invoked from a real terminal.
    if !term.is_term() {
        assert!(matches!(
            Input::<String>::new().interact_on_opt(&term),
            Err(Error::NotTerminal)
        ));
        assert!(matches!(
            Select::new().item(OwnedValue, "One").interact_on_opt(&term),
            Err(Error::NotTerminal)
        ));
    }
}

#[cfg(feature = "fuzzy")]
#[test]
fn fuzzy_search_is_available_through_the_same_public_widgets() {
    let _ = Select::new().item(1, "One").search(SearchMode::Fuzzy);
    let _ = MultiSelect::new().item(1, "One").search(SearchMode::Fuzzy);
}

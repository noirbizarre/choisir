//! Commands asking the user something.

use super::{
    Answer, ChoiceArgs, ConfirmArgs, Counter, Descriptions, InputArgs, InputType, MultiSelectArgs,
    PasswordArgs, Position, Presentation, Search, SearchIn, SelectArgs,
    choices::{self, Choice, Entry, text},
    failure::Failure,
    interrupt, output,
};
use choisir::{
    Confirm, ConfirmPosition, ContextPosition, CounterPosition, DescriptionPosition, Input,
    MultiSelect, MultiSelectItem, PromptLayout, SearchFields, SearchMode, Select, SelectItem,
    theme::MinimalTheme,
};
use serde_json::Value;
use std::{fmt::Display, str::FromStr};

impl Presentation {
    /// `extra_keys` tells whether the prompt has keys a user would not try unprompted.
    fn layout(&self, extra_keys: bool) -> PromptLayout {
        PromptLayout {
            help_position: match self.help_position {
                Position::Inline => ContextPosition::Inline,
                Position::Above => ContextPosition::Above,
                Position::Below => ContextPosition::Below,
                Position::Footer => ContextPosition::Footer,
            },
            // Hints repeating Enter, Escape and the arrows only take room away from the question.
            keybindings_position: if self.show_keys || (extra_keys && !self.hide_keys) {
                ContextPosition::Footer
            } else {
                ContextPosition::Hidden
            },
            ..PromptLayout::default()
        }
    }

    fn help(&self) -> String {
        // Empty help draws nothing, so an omitted option needs no separate path.
        self.help_text.clone().unwrap_or_default()
    }
}

impl From<Counter> for CounterPosition {
    fn from(counter: Counter) -> Self {
        match counter {
            Counter::None => Self::None,
            Counter::Prompt => Self::Prompt,
            Counter::Footer => Self::Footer,
        }
    }
}

pub fn input(args: InputArgs) -> Result<i32, Failure> {
    let answer = match args.kind {
        InputType::Text => input_text(args)?,
        InputType::Integer => input_number::<i64>(args, |_| true)?,
        // `f64` parses "NaN" and "inf", which no script expects from a number.
        InputType::Number => input_number::<f64>(args, |number| number.is_finite())?,
    };
    output::line(&answer)?;
    Ok(0)
}

fn input_text(args: InputArgs) -> Result<String, Failure> {
    if args.min.is_some() || args.max.is_some() {
        return Err(Failure::usage(
            "--min and --max only apply to numbers",
            "Add `--type integer` or `--type number`, or use --min-length and --max-length.",
        ));
    }
    let mut input = Input::<String>::new().counter(args.counter.into());
    if let Some(minimum) = args.min_length {
        input = input.min_length(minimum);
    }
    if let Some(maximum) = args.max_length {
        input = input.max_length(maximum);
    }
    if let Some(pattern) = &args.pattern {
        input = input.pattern(pattern);
    }
    if let Some(default) = &args.default {
        input = input.default(default.clone());
    }
    ask(input, args)
}

fn input_number<T>(args: InputArgs, accept: fn(&T) -> bool) -> Result<String, Failure>
where
    T: FromStr<Err: Display> + Display + PartialOrd,
{
    if args.min_length.is_some()
        || args.max_length.is_some()
        || args.pattern.is_some()
        || !matches!(args.counter, Counter::None)
    {
        return Err(Failure::usage(
            "--min-length, --max-length, --pattern and --counter only apply to text",
            "Use --min and --max to limit a number.",
        ));
    }
    if args.allow_empty {
        return Err(Failure::usage(
            "an empty answer is not a number",
            "Use --default to accept an empty answer.",
        ));
    }
    let parse = |name: &str, value: &Option<String>| {
        value
            .as_deref()
            .map(|value| match value.parse::<T>() {
                Ok(number) if accept(&number) => Ok(number),
                _ => Err(Failure::usage(
                    format!("--{name} is not a valid number: `{value}`"),
                    "Use a number matching --type.",
                )),
            })
            .transpose()
    };
    let mut input = Input::<T>::new().validate_with(move |number: &T| {
        if accept(number) {
            Ok(())
        } else {
            Err("Enter a finite number")
        }
    });
    if let Some(minimum) = parse("min", &args.min)? {
        input = input.min_value(minimum);
    }
    if let Some(maximum) = parse("max", &args.max)? {
        input = input.max_value(maximum);
    }
    if let Some(default) = parse("default", &args.default)? {
        input = input.default(default);
    }
    ask(input, args)
}

fn ask<T>(mut input: Input<'_, T>, args: InputArgs) -> Result<String, Failure>
where
    T: FromStr<Err: Display> + Display,
{
    if let Some(initial) = args.initial {
        input = input.with_initial_text(initial);
    }
    interrupt::restore_after_prompt()?;
    let answer = input
        .with_prompt(args.prompt)
        .with_help(args.presentation.help())
        // Editing keys behave as in any text field.
        .layout(args.presentation.layout(false))
        .report(!args.presentation.no_summary)
        .allow_empty(args.allow_empty)
        .interact()?;
    Ok(answer.to_string())
}

pub fn password(args: PasswordArgs) -> Result<i32, Failure> {
    let theme = MinimalTheme::default();
    let mut password = dialoguer::Password::with_theme(&theme)
        .with_prompt(args.prompt)
        .allow_empty_password(args.allow_empty)
        .report(!args.no_summary);
    if args.confirm {
        password = password.with_confirmation(args.confirm_prompt, "The answers differ");
    }
    interrupt::restore_after_prompt()?;
    output::line(&password.interact()?)?;
    Ok(0)
}

pub fn confirm(args: ConfirmArgs) -> Result<i32, Failure> {
    // The buttons already show what can be answered.
    let mut layout = args.presentation.layout(false);
    if args.below {
        layout.confirm_position = ConfirmPosition::Below;
    }
    let mut confirm = Confirm::new()
        .with_prompt(args.prompt)
        .with_help(args.presentation.help())
        .layout(layout)
        .report(!args.presentation.no_summary)
        .wait_for_newline(args.wait_for_enter);
    if let Some(default) = args.default {
        confirm = confirm.default(matches!(default, Answer::Yes));
    }
    interrupt::restore_after_prompt()?;
    // The optional variant, because the strict one ignores Escape.
    let accepted = confirm.interact_opt()?.ok_or(Failure::Cancelled)?;
    Ok(i32::from(!accepted))
}

fn choice_layout(args: &ChoiceArgs, extra_keys: bool) -> PromptLayout {
    PromptLayout {
        description_position: match args.descriptions {
            Descriptions::Below => DescriptionPosition::Below,
            Descriptions::Inline => DescriptionPosition::Inline,
        },
        ..args.presentation.layout(extra_keys)
    }
}

// Select and MultiSelect expose the same builders without sharing a trait.
macro_rules! configure {
    ($widget:expr, $args:expr, $extra_keys:expr) => {
        $widget
            .with_prompt($args.prompt.as_str())
            .with_help($args.presentation.help())
            .layout(choice_layout(&$args, $extra_keys))
            .report(!$args.presentation.no_summary)
            .search(match $args.search {
                Search::None => SearchMode::Disabled,
                Search::Typeahead => SearchMode::Typeahead,
                Search::Fuzzy => SearchMode::Fuzzy,
            })
            .search_fields(match $args.search_in {
                SearchIn::Label => SearchFields::Label,
                SearchIn::Description => SearchFields::Description,
                SearchIn::Both => SearchFields::LabelAndDescription,
            })
            .vim_navigation($args.vim)
            .page_navigation($args.pages)
    };
}

fn item(choice: Choice) -> SelectItem<Value> {
    let mut item = SelectItem::new(choice.value, choice.label);
    if let Some(description) = choice.description {
        item = item.with_description(description);
    }
    if let Some(key) = choice.shortcut {
        item = item.shortcut(key);
    }
    item
}

fn unknown(option: &str, value: &str) -> Failure {
    Failure::usage(
        format!("--{option} is not one of the choices: `{value}`"),
        "Use the value of a choice rather than its label.",
    )
}

pub fn select(args: SelectArgs) -> Result<i32, Failure> {
    let choices = choices::load(&args.choices)?
        .into_iter()
        .map(|entry| match entry {
            Entry::Choice(choice) => Ok(choice),
            Entry::Section { .. } => Err(Failure::usage(
                "sections only apply to multi-select",
                "List the choices without sections.",
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let default = match &args.default {
        Some(value) => choices
            .iter()
            .position(|choice| text(&choice.value) == *value)
            .ok_or_else(|| unknown("default", value))?,
        None => choices
            .iter()
            .position(|choice| choice.selected)
            .unwrap_or_default(),
    };
    // Vim keys are search text while searching, so they only add keys without it.
    let extra_keys = args.choices.pages
        || (args.choices.vim && matches!(args.choices.search, Search::None))
        || choices.iter().any(|choice| choice.shortcut.is_some());
    let mut select = Select::new()
        .choices(choices.into_iter().map(item))
        .default(default);
    if args.inline {
        select = select.inline();
    }
    interrupt::restore_after_prompt()?;
    let value = configure!(select, args.choices, extra_keys).interact()?;
    output::one(args.choices.output_format, &value)?;
    Ok(0)
}

pub fn multi_select(args: MultiSelectArgs) -> Result<i32, Failure> {
    let entries = choices::load(&args.choices)?;
    // Defaults address rows, and a section header takes one.
    let mut rows: Vec<Option<&Choice>> = Vec::new();
    for entry in &entries {
        match entry {
            Entry::Choice(choice) => rows.push(Some(choice)),
            Entry::Section { choices, .. } => {
                rows.push(None);
                rows.extend(choices.iter().map(Some));
            }
        }
    }
    let listed = || rows.iter().flatten();
    output::check(
        args.choices.output_format,
        listed().map(|choice| &choice.value),
    )?;
    if let Some(value) = args
        .selected
        .iter()
        .find(|value| !listed().any(|choice| text(&choice.value) == **value))
    {
        return Err(unknown("selected", value));
    }
    let selected: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            row.is_some_and(|choice| {
                choice.selected || args.selected.contains(&text(&choice.value))
            })
        })
        .map(|(index, _)| index)
        .collect();
    let mut select = MultiSelect::new()
        .choices(entries.into_iter().map(|entry| match entry {
            Entry::Choice(choice) => MultiSelectItem::Item(item(choice)),
            Entry::Section { label, choices } => {
                MultiSelectItem::section(label, choices.into_iter().map(item))
            }
        }))
        .defaults(&selected)
        .counter(args.counter.into());
    if let Some(minimum) = args.min {
        select = select.min(minimum);
    }
    if let Some(maximum) = args.max {
        select = select.max(maximum);
    }
    interrupt::restore_after_prompt()?;
    // Space and Ctrl+A cannot be guessed.
    let values = configure!(select, args.choices, true).interact()?;
    output::many(args.choices.output_format, values)?;
    Ok(0)
}

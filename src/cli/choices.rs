//! Choices from arguments, stdin or a file.

use super::{ChoiceArgs, InputFormat, failure::Failure};
use serde_json::{Map, Value};
use std::io::{IsTerminal, Read, stdin};

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    // Kept as JSON so that `--output-format json` returns a number for a number.
    pub value: Value,
    pub label: String,
    pub description: Option<String>,
    pub shortcut: Option<char>,
    pub selected: bool,
}

#[derive(Debug, PartialEq)]
pub enum Entry {
    Choice(Choice),
    Section { label: String, choices: Vec<Choice> },
}

/// The value as scripts write it: texts without JSON quotes.
pub fn text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

pub fn load(args: &ChoiceArgs) -> Result<Vec<Entry>, Failure> {
    let delimiter = delimiter(args)?;
    if !args.items.is_empty() {
        return Ok(args
            .items
            .iter()
            .map(|item| Entry::Choice(split(item, delimiter.as_deref())))
            .collect());
    }
    let content = read(args)?;
    if args.input_format == InputFormat::Json {
        return json(&content);
    }
    let separator = if args.input_format == InputFormat::Null {
        '\0'
    } else {
        '\n'
    };
    Ok(content
        .split(separator)
        .map(|item| match separator {
            // Files written on Windows would otherwise return values ending with a carriage return.
            '\n' => item.strip_suffix('\r').unwrap_or(item),
            _ => item,
        })
        .filter(|item| !item.is_empty())
        .map(|item| Entry::Choice(split(item, delimiter.as_deref())))
        .collect())
}

fn delimiter(args: &ChoiceArgs) -> Result<Option<String>, Failure> {
    let Some(delimiter) = &args.delimiter else {
        return Ok(None);
    };
    if delimiter.is_empty() {
        return Err(Failure::usage(
            "the delimiter is empty",
            "Use the text between the value and the label, such as `--delimiter :`.",
        ));
    }
    if args.input_format == InputFormat::Json {
        return Err(Failure::usage(
            "a delimiter does not apply to JSON choices",
            "Use the `label` and `description` fields.",
        ));
    }
    Ok(Some(delimiter.replace("\\t", "\t")))
}

fn read(args: &ChoiceArgs) -> Result<String, Failure> {
    let mut content = String::new();
    match args.input_file.as_deref() {
        Some(path) if path.as_os_str() != "-" => {
            content = std::fs::read_to_string(path)
                .map_err(Failure::io(format!("read `{}`", path.display())))?;
        }
        _ if stdin().is_terminal() => {
            return Err(Failure::usage(
                "there are no choices",
                "Provide them as arguments, on stdin or with `--input-file`.",
            ));
        }
        // console reads keys from stdin itself on Windows, so consuming it here would end the prompt.
        _ if cfg!(windows) => {
            return Err(Failure::usage(
                "choices cannot be read from stdin on Windows",
                "Provide them as arguments or with `--input-file`.",
            ));
        }
        _ => {
            stdin()
                .read_to_string(&mut content)
                .map_err(Failure::io("read the choices from stdin"))?;
        }
    }
    Ok(content)
}

fn split(item: &str, delimiter: Option<&str>) -> Choice {
    let mut parts = match delimiter {
        Some(delimiter) => item.splitn(3, delimiter).collect(),
        None => vec![item],
    }
    .into_iter();
    let value = parts.next().unwrap_or_default();
    let mut next = || parts.next().filter(|part| !part.is_empty());
    Choice {
        value: Value::from(value),
        label: next().unwrap_or(value).to_owned(),
        description: next().map(str::to_owned),
        shortcut: None,
        selected: false,
    }
}

const JSON_HELP: &str = "Use an array of texts, numbers, \
    {\"value\", \"label\", \"description\", \"shortcut\", \"selected\"} objects, \
    or {\"section\", \"choices\"} objects.";

fn json(content: &str) -> Result<Vec<Entry>, Failure> {
    let invalid = |message: String| Failure::usage(message, JSON_HELP);
    let content: Value = serde_json::from_str(content)
        .map_err(|error| invalid(format!("the choices are not valid JSON: {error}")))?;
    let Value::Array(entries) = content else {
        return Err(invalid("the JSON choices are not an array".into()));
    };
    entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            entry_from(entry).map_err(|problem| invalid(format!("choice {}: {problem}", index + 1)))
        })
        .collect()
}

fn entry_from(entry: Value) -> Result<Entry, String> {
    match entry {
        Value::Object(mut fields) if fields.contains_key("section") => {
            let label = take_text(&mut fields, "section")?.unwrap_or_default();
            let Some(Value::Array(choices)) = fields.shift_remove("choices") else {
                return Err("a section needs a `choices` array".into());
            };
            no_more(&fields)?;
            let choices = choices
                .into_iter()
                .map(choice_from)
                .collect::<Result<_, _>>()?;
            Ok(Entry::Section { label, choices })
        }
        entry => choice_from(entry).map(Entry::Choice),
    }
}

fn choice_from(entry: Value) -> Result<Choice, String> {
    let mut fields = match entry {
        Value::Object(fields) => fields,
        value => Map::from_iter([("value".to_owned(), value)]),
    };
    let value = match fields.shift_remove("value") {
        Some(value @ (Value::String(_) | Value::Number(_) | Value::Bool(_))) => value,
        Some(_) => return Err("`value` must be a text, a number or a boolean".into()),
        None => return Err("`value` is missing".into()),
    };
    let label = take_text(&mut fields, "label")?.unwrap_or_else(|| text(&value));
    let description = take_text(&mut fields, "description")?;
    let shortcut = match take_text(&mut fields, "shortcut")? {
        Some(key) => {
            let mut characters = key.chars();
            match (characters.next(), characters.next()) {
                (Some(key), None) => Some(key),
                _ => return Err("`shortcut` must be a single character".into()),
            }
        }
        None => None,
    };
    let selected = match fields.shift_remove("selected") {
        Some(Value::Bool(selected)) => selected,
        Some(Value::Null) | None => false,
        Some(_) => return Err("`selected` must be true or false".into()),
    };
    // A misspelled field would otherwise be ignored and only show as a missing label.
    no_more(&fields)?;
    Ok(Choice {
        value,
        label,
        description,
        shortcut,
        selected,
    })
}

fn take_text(fields: &mut Map<String, Value>, name: &str) -> Result<Option<String>, String> {
    match fields.shift_remove(name) {
        Some(Value::String(text)) => Ok(Some(text)),
        // Serializers commonly write absent optional fields as null.
        Some(Value::Null) | None => Ok(None),
        Some(_) => Err(format!("`{name}` must be a text")),
    }
}

fn no_more(fields: &Map<String, Value>) -> Result<(), String> {
    match fields.keys().next() {
        Some(name) => Err(format!("unknown field `{name}`")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delimiter_separates_the_value_label_and_description() {
        let parts = |item, delimiter| {
            let choice = split(item, delimiter);
            (text(&choice.value), choice.label, choice.description)
        };
        assert_eq!(parts("a:b", None), ("a:b".into(), "a:b".into(), None));
        assert_eq!(parts("a", Some(":")), ("a".into(), "a".into(), None));
        assert_eq!(parts("a:A", Some(":")), ("a".into(), "A".into(), None));
        assert_eq!(
            parts("a::d:e", Some(":")),
            ("a".into(), "a".into(), Some("d:e".into()))
        );
    }

    #[test]
    fn json_choices_keep_their_value_type_and_metadata() {
        let entries = json(
            r#"["a", 2, {"value": true, "label": "Yes", "description": null, "shortcut": "y", "selected": true},
                {"section": "S", "choices": ["b"]}]"#,
        )
        .unwrap();
        let [
            Entry::Choice(a),
            Entry::Choice(two),
            Entry::Choice(yes),
            Entry::Section { label, choices },
        ] = entries.as_slice()
        else {
            panic!("{entries:?}");
        };
        assert_eq!((&a.value, a.label.as_str()), (&Value::from("a"), "a"));
        assert_eq!((&two.value, two.label.as_str()), (&Value::from(2), "2"));
        assert_eq!(yes.value, Value::from(true));
        assert_eq!((yes.shortcut, yes.selected), (Some('y'), true));
        assert_eq!(yes.description, None);
        assert_eq!((label.as_str(), choices.len()), ("S", 1));
    }

    #[test]
    fn malformed_json_choices_say_which_one_is_wrong() {
        for (content, expected) in [
            ("{", "not valid JSON"),
            ("{}", "not an array"),
            (r#"["a", {}]"#, "choice 2: `value` is missing"),
            (r#"[{"value": []}]"#, "choice 1: `value` must be"),
            (r#"[{"value": "a", "title": "A"}]"#, "unknown field `title`"),
            (r#"[{"value": "a", "shortcut": "ab"}]"#, "single character"),
            (r#"[{"section": "S"}]"#, "`choices` array"),
        ] {
            let failure = json(content).unwrap_err();
            assert!(failure.to_string().contains(expected), "{failure}");
            assert_eq!(failure.exit_code(), 2);
        }
    }
}

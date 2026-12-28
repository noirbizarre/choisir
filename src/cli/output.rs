//! Results on stdout.

use super::{OutputFormat, choices::text, failure::Failure};
use serde_json::Value;
use std::io::{Write, stdout};

/// Reject values the format cannot separate, before the user spends time answering.
pub fn check<'a>(
    format: OutputFormat,
    values: impl IntoIterator<Item = &'a Value>,
) -> Result<(), Failure> {
    let (separator, name) = match format {
        OutputFormat::Lines => ('\n', "a line break"),
        OutputFormat::Null => ('\0', "a null character"),
        OutputFormat::Json => return Ok(()),
    };
    if values
        .into_iter()
        .any(|value| text(value).contains(separator))
    {
        return Err(Failure::usage(
            format!("a value contains {name}, which also separates the results"),
            "Use `--output-format json`.",
        ));
    }
    Ok(())
}

pub fn one(format: OutputFormat, value: &Value) -> Result<(), Failure> {
    write(&match format {
        OutputFormat::Json => format!("{value}\n"),
        _ => plain(format, [value]),
    })
}

pub fn many(format: OutputFormat, values: Vec<Value>) -> Result<(), Failure> {
    write(&match format {
        OutputFormat::Json => format!("{}\n", Value::Array(values)),
        _ => plain(format, &values),
    })
}

pub fn line(value: &str) -> Result<(), Failure> {
    write(&format!("{value}\n"))
}

fn plain<'a>(format: OutputFormat, values: impl IntoIterator<Item = &'a Value>) -> String {
    let end = if format == OutputFormat::Null {
        '\0'
    } else {
        '\n'
    };
    values
        .into_iter()
        .flat_map(|value| [text(value), end.to_string()])
        .collect()
}

fn write(content: &str) -> Result<(), Failure> {
    let mut stdout = stdout().lock();
    // Flushed here: `process::exit` does not report a failed flush, and the script would read nothing.
    stdout
        .write_all(content.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(Failure::io("write the result to stdout"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_is_terminated_and_no_value_writes_nothing() {
        let values = [Value::from("a b"), Value::from(2)];
        assert_eq!(plain(OutputFormat::Lines, &values), "a b\n2\n");
        assert_eq!(plain(OutputFormat::Null, &values), "a b\x002\0");
        assert_eq!(plain(OutputFormat::Lines, []), "");
    }

    #[test]
    fn values_containing_the_separator_need_another_format() {
        let values = [Value::from("a\nb")];
        assert!(check(OutputFormat::Lines, &values).is_err());
        assert!(check(OutputFormat::Null, &values).is_ok());
        assert!(check(OutputFormat::Null, &[Value::from("a\0b")]).is_err());
        assert!(check(OutputFormat::Json, &values).is_ok());
    }
}

//! A progress bar driven by lines on stdin.

use super::{ProgressArgs, failure::Failure, interrupt};
use indicatif::{ProgressBar, ProgressStyle};
use std::io::{BufRead, IsTerminal, stdin};

#[derive(Debug, PartialEq)]
enum Position {
    At(u64),
    Forward(u64),
}

pub fn run(args: ProgressArgs) -> Result<i32, Failure> {
    let input = stdin();
    if input.is_terminal() {
        return Err(Failure::usage(
            "there are no progress updates",
            "Pipe lines such as `12` or `+1 file.txt` to this command.",
        ));
    }
    interrupt::restore_terminal()?;
    let (bar, template) = match args.total {
        Some(total) => (
            ProgressBar::new(total),
            "{prefix}{bar:40.green/blue} {pos}/{len} {wide_msg:.dim}",
        ),
        None => (
            ProgressBar::new_spinner(),
            "{spinner:.blue} {prefix}{pos} {wide_msg:.dim}",
        ),
    };
    let title = if args.title.is_empty() {
        args.title
    } else {
        format!("{} ", args.title)
    };
    let bar = bar
        .with_style(
            ProgressStyle::with_template(template)
                .expect("valid template")
                // The remainder differs by shape too, so the position stays readable without color.
                .progress_chars("━╸┅"),
        )
        .with_prefix(title);
    bar.tick();

    let result = follow(input.lock(), &bar);
    if args.clear {
        bar.finish_and_clear();
    } else {
        // Leaves the position reached: an early end of input is not a completion.
        bar.abandon();
    }
    result.map(|()| 0)
}

fn follow(input: impl BufRead, bar: &ProgressBar) -> Result<(), Failure> {
    for (index, line) in input.lines().enumerate() {
        let line = line.map_err(Failure::io("read the progress updates"))?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (position, message) = parse(line).ok_or_else(|| {
            Failure::usage(
                format!("line {} is not a progress update: `{line}`", index + 1),
                "Start each line with a position such as `12`, or an advance such as `+1`.",
            )
        })?;
        bar.set_position(match position {
            Position::At(position) => position,
            Position::Forward(steps) => bar.position().saturating_add(steps),
        });
        if let Some(message) = message {
            bar.set_message(message.to_owned());
        }
    }
    Ok(())
}

fn parse(line: &str) -> Option<(Position, Option<&str>)> {
    let (number, message) = match line.split_once(char::is_whitespace) {
        Some((number, message)) => (number, Some(message.trim_start())),
        None => (line, None),
    };
    // `parse` accepts a leading plus itself, so `++1` would otherwise pass.
    let (digits, forward) = match number.strip_prefix('+') {
        Some(digits) => (digits, true),
        None => (number, false),
    };
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let count = digits.parse().ok()?;
    Some((
        if forward {
            Position::Forward(count)
        } else {
            Position::At(count)
        },
        message,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_are_a_position_or_an_advance_with_an_optional_message() {
        assert_eq!(parse("12"), Some((Position::At(12), None)));
        assert_eq!(
            parse("+1 a file.txt"),
            Some((Position::Forward(1), Some("a file.txt")))
        );
        for line in ["", "+", "++1", "-1", "1.5", "50%", "file 1"] {
            assert_eq!(parse(line), None, "{line}");
        }
    }

    #[test]
    fn updates_accumulate_and_the_last_message_stays() {
        let bar = ProgressBar::hidden();
        follow(&b"5 five\n\n+2\r\n+1\n"[..], &bar).unwrap();
        assert_eq!((bar.position(), bar.message()), (8, "five".into()));
        follow(&b"+18446744073709551615\n"[..], &bar).unwrap();
        assert_eq!(bar.position(), u64::MAX);
    }

    #[test]
    fn a_malformed_update_reports_its_line_number() {
        let failure = follow(&b"1\n\nx\n"[..], &ProgressBar::hidden()).unwrap_err();
        assert!(failure.to_string().starts_with("line 3 "), "{failure}");
        assert_eq!(failure.exit_code(), 2);
    }
}

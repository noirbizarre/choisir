//! The executable without a terminal: exit codes, streams and commands needing no answer.

use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn choisir(arguments: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_choisir"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command rejecting its arguments exits without reading, which closes the pipe.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

#[track_caller]
fn fails(arguments: &[&str], input: &str, code: i32, message: &str) {
    let output = choisir(arguments, input);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "{stderr}");
    assert!(output.stdout.is_empty(), "a failure wrote a result");
    // Reports wrap long messages, at 80 columns without a terminal.
    let words: Vec<_> = stderr
        .split_whitespace()
        .filter(|word| *word != "│")
        .collect();
    assert!(words.join(" ").contains(message), "{stderr}");
}

/// Run with these color variables only: developers and CI runners set their own.
fn with_colors(arguments: &[&str], variables: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_choisir"));
    for name in [
        "NO_COLOR",
        "FORCE_COLOR",
        "CLICOLOR",
        "CLICOLOR_FORCE",
        "NO_GRAPHICS",
    ] {
        command.env_remove(name);
    }
    command
        .args(arguments)
        .envs(variables.iter().copied())
        .output()
        .unwrap()
}

#[test]
fn color_variables_apply_equally_to_help_argument_errors_and_reports() {
    for (variables, colored) in [
        (&[][..], false),
        (&[("FORCE_COLOR", "1")], true),
        (&[("FORCE_COLOR", "0")], false),
        (&[("CLICOLOR_FORCE", "1")], true),
        (&[("NO_COLOR", ""), ("FORCE_COLOR", "1")], true),
        (
            &[
                ("NO_COLOR", "1"),
                ("FORCE_COLOR", "1"),
                ("CLICOLOR_FORCE", "1"),
            ],
            false,
        ),
    ] {
        for (arguments, code) in [
            (&["--help"][..], 0),
            (&["select", "--help"], 0),
            (&["select", "--unknown"], 2),
            (&["spin", "--", "choisir-does-not-exist"], 127),
        ] {
            let output = with_colors(arguments, variables);
            assert_eq!(output.status.code(), Some(code), "{arguments:?}");
            let (written, other) = if code == 0 {
                (output.stdout, output.stderr)
            } else {
                (output.stderr, output.stdout)
            };
            assert!(other.is_empty(), "{arguments:?} wrote to both streams");
            assert!(!written.is_empty(), "{arguments:?} wrote nothing");
            assert_eq!(
                written.contains(&b'\x1b'),
                colored,
                "{arguments:?} with {variables:?}"
            );
        }
    }
}

#[test]
fn color_options_win_over_variables_for_help_argument_errors_and_reports() {
    for (option, variable, colored) in [
        ("--color", ("NO_COLOR", "1"), true),
        ("--no-color", ("FORCE_COLOR", "1"), false),
    ] {
        for (arguments, code) in [
            (&[option, "--help"][..], 0),
            (&["select", "--help", option], 0),
            (&[option, "select", "--unknown"], 2),
            (&["select", "--unknown", option], 2),
            (&[option, "spin", "--", "choisir-does-not-exist"], 127),
            (&["spin", option, "--", "choisir-does-not-exist"], 127),
        ] {
            let output = with_colors(arguments, &[variable]);
            assert_eq!(output.status.code(), Some(code), "{arguments:?}");
            let written = if code == 0 {
                output.stdout
            } else {
                output.stderr
            };
            assert!(!written.is_empty(), "{arguments:?} wrote nothing");
            assert_eq!(written.contains(&b'\x1b'), colored, "{arguments:?}");
        }
    }
}

#[test]
fn opposite_color_options_are_an_argument_error() {
    for arguments in [
        &["--color", "--no-color", "select", "a"][..],
        &["--color", "select", "--no-color", "a"],
    ] {
        let output = with_colors(arguments, &[]);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(output.stdout.is_empty(), "{arguments:?}");
    }
}

#[test]
fn color_options_of_the_command_spin_runs_are_left_to_it() {
    // The failure is reported by choisir, so its colors tell whether it read the option.
    for arguments in [
        &["spin", "--", "choisir-does-not-exist", "--color"][..],
        &["spin", "choisir-does-not-exist", "--color"],
    ] {
        let output = with_colors(arguments, &[]);
        assert_eq!(output.status.code(), Some(127), "{arguments:?}");
        assert!(!output.stderr.contains(&b'\x1b'), "{arguments:?}");
    }
}

#[test]
fn a_redirected_failure_is_a_complete_report_without_terminal_sequences() {
    let output = with_colors(&["spin", "--", "choisir-does-not-exist"], &[]);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains('\u{1b}'), "{stderr:?}");
    assert!(stderr.starts_with("choisir::cli::spawn\n"), "{stderr}");
    // The cause itself is worded by the operating system.
    for part in [
        "× could not run `choisir-does-not-exist`\n",
        "╰─▶ ",
        "help: Check the command name",
    ] {
        assert!(stderr.contains(part), "{part:?} is missing: {stderr}");
    }
}

#[test]
fn every_prompt_reports_a_missing_terminal_with_its_own_exit_code() {
    for arguments in [
        &["input"][..],
        &["password"],
        &["confirm", "Sure?"],
        &["select", "a", "b"],
        &["multi-select", "a", "b"],
    ] {
        fails(arguments, "", 3, "no interactive terminal");
    }
}

#[test]
fn invalid_configuration_is_reported_before_looking_for_a_terminal() {
    for (arguments, message) in [
        (&["select", "a", "--default", "b"][..], "--default is not"),
        (
            &["multi-select", "a", "--selected", "b"],
            "--selected is not",
        ),
        (
            &["multi-select", "a", "--min", "2"],
            "bounds are impossible",
        ),
        (&["multi-select", "a\nb"], "a line break"),
        (&["select", "a", "--delimiter", ""], "delimiter is empty"),
        (&["input", "--min", "1"], "only apply to numbers"),
        (
            &["input", "--type", "integer", "--pattern", "x"],
            "only apply to text",
        ),
        (
            &["input", "--type", "integer", "--min", "1.5"],
            "--min is not a valid number",
        ),
        (
            &["input", "--type", "number", "--max", "NaN"],
            "--max is not a valid number",
        ),
        (&["input", "--pattern", "("], "pattern"),
        (&["select", "--unknown"], "--unknown"),
    ] {
        fails(arguments, "", 2, message);
    }
}

#[test]
fn an_unreadable_choice_file_is_an_input_failure() {
    let arguments = ["select", "--input-file", "does-not-exist"];
    fails(&arguments, "", 4, "could not read `does-not-exist`");
}

#[cfg(windows)]
#[test]
fn piped_choices_are_refused_on_windows() {
    fails(
        &["select"],
        "a\nb\n",
        2,
        "cannot be read from stdin on Windows",
    );
}

#[cfg(unix)]
#[test]
fn piped_choices_are_validated_before_looking_for_a_terminal() {
    fails(&["select"], "\n\n", 2, "there are no choices");
    let json = ["select", "--input-format", "json"];
    fails(&json, "[{}]", 2, "choice 1: `value` is missing");
    fails(
        &json,
        r#"[{"section": "S", "choices": ["a"]}]"#,
        2,
        "sections only",
    );
    fails(&json, r#"["a"]"#, 3, "no interactive terminal");
}

#[test]
fn progress_consumes_its_updates_without_a_terminal() {
    let output = choisir(&["progress", "--total", "3"], "1 one\n+1\n3\n");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    fails(
        &["progress"],
        "1\n50%\n",
        2,
        "line 2 is not a progress update",
    );
}

#[test]
fn spin_reports_a_command_that_cannot_start() {
    fails(
        &["spin", "--", "choisir-does-not-exist"],
        "",
        127,
        "could not run",
    );
}

#[cfg(unix)]
#[test]
fn spin_forwards_streams_and_exit_codes() {
    let script = "cat; echo out; echo err >&2; exit 7";
    let output = choisir(&["spin", "--", "sh", "-c", script], "in\n");
    assert_eq!(output.status.code(), Some(7));
    assert_eq!(output.stdout, b"in\nout\n");
    assert_eq!(output.stderr, b"err\n");

    let output = choisir(&["spin", "--", "sh", "-c", "kill -TERM $$"], "");
    assert_eq!(output.status.code(), Some(128 + 15));
    fails(&["spin", "--", "/"], "", 126, "could not run");
}

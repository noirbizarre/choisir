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

#[test]
fn a_redirected_failure_is_a_complete_report_without_terminal_sequences() {
    let output = Command::new(env!("CARGO_BIN_EXE_choisir"))
        .args(["spin", "--", "choisir-does-not-exist"])
        // Developers and CI runners set these, and both color redirected output.
        .env_remove("FORCE_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("NO_GRAPHICS")
        .output()
        .unwrap();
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

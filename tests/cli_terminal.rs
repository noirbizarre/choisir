//! The executable in a real terminal, used the way scripts use it: stdout redirected.
//!
//! Scripted sessions cannot show which stream a prompt reaches, nor what is left
//! of the terminal after Ctrl+C.
#![cfg(unix)]

use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const UP: &str = "\x1b[A";
const DOWN: &str = "\x1b[B";
const CTRL_C: &str = "\x03";
const ESCAPE: &str = "\x1b";
// Developers and CI runners set these, which would change the colors a test checks.
const UNSET_COLORS: &str = "unset NO_COLOR FORCE_COLOR CLICOLOR CLICOLOR_FORCE";

struct Terminal {
    directory: PathBuf,
    screen: Arc<Mutex<Vec<u8>>>,
    keys: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    // Closing the master hangs up the terminal.
    _master: Box<dyn portable_pty::MasterPty + Send>,
}

struct Answer {
    code: i32,
    stdout: String,
    screen: String,
    // The screen with its escape codes, for what only colors show.
    raw: String,
    modes: String,
}

/// Run a shell line in a new terminal. `choisir` is the executable under test.
fn terminal(line: &str) -> Terminal {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    // nextest runs each test in its own process, so the counter alone would collide.
    let directory = std::env::temp_dir().join(format!(
        "choisir-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&directory).unwrap();

    let pty = NativePtySystem::default()
        .openpty(PtySize {
            rows: 24,
            cols: 100,
            ..PtySize::default()
        })
        .unwrap();
    let mut command = CommandBuilder::new("sh");
    // The trap keeps the shell alive through Ctrl+C, to record what the executable left behind.
    command.args([
        "-c",
        &format!("trap : INT; choisir() {{ \"$CHOISIR\" \"$@\"; }}; {{ {line}; }} > out; echo $? > code; stty -a > modes"),
    ]);
    command.env("CHOISIR", env!("CARGO_BIN_EXE_choisir"));
    command.env("TERM", "xterm");
    command.cwd(&directory);
    let child = pty.slave.spawn_command(command).unwrap();
    // The reader only reaches the end once every slave handle is closed.
    drop(pty.slave);

    let screen = Arc::new(Mutex::new(Vec::new()));
    let mut reader = pty.master.try_clone_reader().unwrap();
    let written = Arc::clone(&screen);
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(count @ 1..) = reader.read(&mut buffer) {
            written.lock().unwrap().extend(&buffer[..count]);
        }
    });
    Terminal {
        directory,
        screen,
        keys: pty.master.take_writer().unwrap(),
        child,
        _master: pty.master,
    }
}

impl Terminal {
    fn screen(&self) -> String {
        let screen = self.screen.lock().unwrap();
        console::strip_ansi_codes(&String::from_utf8_lossy(&screen)).into_owned()
    }

    #[track_caller]
    fn wait(&self, what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "timed out waiting for {what}:\n{}",
                self.screen()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Wait for a text on screen, then type.
    #[track_caller]
    fn on(mut self, text: &str, keys: &str) -> Self {
        self.wait(text, || self.screen().contains(text));
        self.keys.write_all(keys.as_bytes()).unwrap();
        self.keys.flush().unwrap();
        self
    }

    #[track_caller]
    fn end(mut self) -> Answer {
        let start = Instant::now();
        while self.child.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "still running:\n{}",
                self.screen()
            );
            thread::sleep(Duration::from_millis(10));
        }
        let read = |name| std::fs::read_to_string(self.directory.join(name)).unwrap();
        let answer = Answer {
            code: read("code").trim().parse().unwrap(),
            stdout: read("out"),
            screen: self.screen(),
            raw: String::from_utf8_lossy(&self.screen.lock().unwrap()).into_owned(),
            modes: read("modes"),
        };
        std::fs::remove_dir_all(&self.directory).unwrap();
        answer
    }
}

impl Answer {
    #[track_caller]
    fn is(&self, code: i32, stdout: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str()),
            (code, stdout),
            "{}",
            self.screen
        );
        // `-echo` is how stty reports a terminal that no longer shows what is typed.
        assert!(
            !self.modes.contains("-echo "),
            "echo is off: {}",
            self.modes
        );
        assert!(!self.modes.contains("-icanon"), "raw mode: {}", self.modes);
    }
}

#[test]
fn only_the_answer_reaches_stdout() {
    let answer = terminal("choisir input --prompt Name --help-text Why")
        .on("Name", "Ada L\r")
        .end();
    answer.is(0, "Ada L\n");
    assert!(answer.screen.contains("Why"));
}

#[test]
fn input_retries_until_the_constraints_are_met() {
    terminal("choisir input --prompt Port --type integer --min 1024 --default 8080")
        .on("8080", "80\r")
        .on("at least 1024", "80\r")
        .end()
        .is(0, "8080\n");
}

#[test]
fn an_empty_answer_returns_the_default() {
    terminal("choisir input --prompt Ratio --type number --default -0.5")
        .on("-0.5", "\r")
        .end()
        .is(0, "-0.5\n");
}

#[test]
fn select_returns_the_value_rather_than_the_label() {
    terminal("choisir select --prompt Env --delimiter : dev:Development prod:Production:Careful")
        .on("Careful", &format!("{DOWN}\r"))
        .end()
        .is(0, "prod\n");
}

#[test]
fn piped_choices_leave_the_keyboard_usable() {
    terminal("printf 'main\\nfeat/cli\\n' | choisir select --prompt Branch --search fuzzy")
        .on("feat/cli", "fcl")
        // The query itself is not displayed: its effect is that the second choice takes the focus.
        .on("> feat/cli", "\r")
        .end()
        .is(0, "feat/cli\n");
}

#[test]
fn multi_select_writes_values_in_their_original_order() {
    let line = "choisir multi-select --prompt Checks --selected test fmt lint test";
    terminal(line).on("lint", " \r").end().is(0, "fmt\ntest\n");
    terminal(&format!("{line} --output-format null | tr '\\0' ,"))
        .on("lint", " \r")
        .end()
        .is(0, "fmt,test,");
}

#[test]
fn json_choices_support_sections_and_typed_results() {
    let choices =
        r#"[{"section": "Ports", "choices": [80, {"value": 443, "selected": true}]}, "none"]"#;
    terminal(&format!(
        "echo '{choices}' | choisir multi-select --prompt P --input-format json --output-format json"
    ))
    .on("none", &format!("{UP} \r"))
    .end()
    .is(0, "[443,\"none\"]\n");
}

#[test]
fn an_empty_selection_is_an_accepted_answer() {
    terminal("choisir multi-select --prompt P a b")
        .on("b", "\r")
        .end()
        .is(0, "");
}

#[test]
fn confirm_answers_through_the_exit_code() {
    for (keys, code) in [("y", 0), ("n", 1), ("\r", 1), (ESCAPE, 130), (CTRL_C, 130)] {
        terminal("choisir confirm Sure --default no")
            .on("Sure", keys)
            .end()
            .is(code, "");
    }
}

#[test]
fn key_hints_are_shown_only_for_prompts_with_extra_keys() {
    let shortcut = r#"echo '[{"value": "a", "shortcut": "x"}]' | choisir select --prompt Q --input-format json"#;
    for (line, shown) in [
        ("choisir input --prompt Q", false),
        ("choisir confirm Q", false),
        ("choisir select --prompt Q a b", false),
        (
            "choisir select --prompt Q --vim --search typeahead a b",
            false,
        ),
        ("choisir select --prompt Q --vim a b", true),
        ("choisir select --prompt Q --pages a b", true),
        (shortcut, true),
        ("choisir multi-select --prompt Q a b", true),
        ("choisir input --prompt Q --show-keys", true),
        ("choisir confirm Q --show-keys", true),
        ("choisir select --prompt Q --show-keys a b", true),
        ("choisir multi-select --prompt Q --hide-keys a b", false),
    ] {
        // The hints are drawn with the question, so they are on screen before the answer.
        let answer = terminal(line).on("Q", CTRL_C).end();
        assert_eq!(
            answer.screen.contains("Enter "),
            shown,
            "{line}:\n{}",
            answer.screen
        );
    }
}

#[test]
fn cancelling_writes_no_result_and_no_error() {
    for keys in [ESCAPE, CTRL_C] {
        let answer = terminal("choisir select --prompt Env a b")
            .on("Env", keys)
            .end();
        answer.is(130, "");
        assert!(!answer.screen.contains("cancelled"), "{}", answer.screen);
    }
}

#[test]
fn a_password_is_never_displayed() {
    let answer = terminal("choisir password --prompt Token --confirm")
        .on("Token", "s3cret\n")
        .on("Repeat password", "other\n")
        .on("The answers differ", "s3cret\n")
        .end_after_repeat();
    answer.is(0, "s3cret\n");
    assert!(!answer.screen.contains("s3cret"), "{}", answer.screen);
    assert!(answer.screen.contains("•••"), "{}", answer.screen);
}

impl Terminal {
    // The second question is already on screen from the first attempt: wait for its next display.
    #[track_caller]
    fn end_after_repeat(mut self) -> Answer {
        self.wait("the second attempt", || {
            self.screen().matches("Repeat password").count() == 2
        });
        self.keys.write_all(b"s3cret\n").unwrap();
        self.end()
    }
}

#[test]
fn ctrl_c_during_a_password_restores_echo() {
    // `is` checks the terminal modes.
    terminal("choisir password --prompt Token")
        .on("Token", CTRL_C)
        .end()
        .is(130, "");
}

#[test]
fn spin_holds_terminal_output_until_the_command_ends() {
    let answer = terminal(
        "choisir spin --title Working -- sh -c 'echo result; echo warning >&2; sleep 0.5; exit 3'",
    )
    .end();
    answer.is(3, "result\n");
    let after = |text: &str| answer.screen.rfind(text);
    assert!(after("Working").is_some());
    assert!(after("warning") > after("Working"), "{}", answer.screen);
}

#[test]
fn ctrl_c_stops_the_command_spin_runs() {
    terminal("choisir spin --title Working -- sleep 30")
        .on("Working", CTRL_C)
        .end()
        .is(130, "");
}

#[test]
fn color_variables_decide_whether_prompts_are_colored() {
    for (variables, colored) in [
        ("", true),
        ("NO_COLOR=", true),
        ("CLICOLOR=0", false),
        ("CLICOLOR=0 FORCE_COLOR=1", true),
        ("NO_COLOR=1 FORCE_COLOR=1 CLICOLOR_FORCE=1", false),
    ] {
        // Exported, because assignments before a shell function are not portable.
        let answer = terminal(&format!(
            "{UNSET_COLORS}; export CHOISIR {variables}; choisir input --prompt Name"
        ))
        .on("Name", "Ada\r")
        .end();
        answer.is(0, "Ada\n");
        // The blue separator: cursor movements are written with or without colors.
        assert_eq!(
            answer.raw.contains("\x1b[34m›"),
            colored,
            "{variables:?}: {:?}",
            answer.raw
        );
    }
}

#[test]
fn color_options_decide_whether_prompts_are_colored_but_never_color_results() {
    for (variable, option, colored) in [
        ("NO_COLOR=1", "--color", true),
        ("FORCE_COLOR=1", "--no-color", false),
    ] {
        let answer = terminal(&format!(
            "{UNSET_COLORS}; export {variable}; choisir input {option} --prompt Name"
        ))
        .on("Name", "Ada\r")
        .end();
        // Compares the whole of stdout, so a colored result fails here.
        answer.is(0, "Ada\n");
        assert_eq!(
            answer.raw.contains("\x1b[34m›"),
            colored,
            "{option}: {:?}",
            answer.raw
        );
    }
}

#[test]
fn redirected_help_is_plain_even_when_stderr_is_a_terminal() {
    let answer = terminal(&format!("{UNSET_COLORS}; choisir --help")).end();
    assert_eq!(answer.code, 0);
    assert!(answer.stdout.contains("Usage:"), "{}", answer.stdout);
    assert!(!answer.stdout.contains('\x1b'), "{:?}", answer.stdout);
}

#[test]
fn progress_draws_on_stderr() {
    let answer = terminal(&format!(
        "{UNSET_COLORS}; printf '1 one\\n+1 two\\n' | choisir progress --title Copy --total 4"
    ))
    .end();
    answer.is(0, "");
    assert!(answer.screen.contains("2/4 two"), "{}", answer.screen);
    // Halfway: a green completed part with its head, then a blue dashed remainder.
    let bar = format!(
        "\x1b[32m{}╸\x1b[34m{}\x1b[0m",
        "━".repeat(20),
        "┅".repeat(19)
    );
    assert!(answer.raw.contains(&bar), "{:?}", answer.raw);
}

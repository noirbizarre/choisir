//! A spinner while another command runs.

use super::{SpinArgs, failure::Failure, interrupt};
use indicatif::{ProgressBar, ProgressStyle};
use std::{
    io::{self, IsTerminal, Read, Write},
    process::{Command, ExitStatus, Stdio},
    thread,
    time::Duration,
};

const INTERVAL: Duration = Duration::from_millis(80);

pub fn run(args: SpinArgs) -> Result<i32, Failure> {
    let (program, arguments) = args
        .command
        .split_first()
        .expect("clap requires the command");
    // Only output sharing the spinner's terminal has to wait. Redirected output keeps streaming.
    let hold = |terminal: bool| {
        if terminal {
            Stdio::piped()
        } else {
            Stdio::inherit()
        }
    };
    interrupt::leave_to_child()?;
    let mut child = Command::new(program)
        .args(arguments)
        .stdout(hold(io::stdout().is_terminal()))
        .stderr(hold(io::stderr().is_terminal()))
        .spawn()
        .map_err(|source| Failure::Spawn {
            program: program.to_string_lossy().into_owned(),
            source,
        })?;

    let spinner = ProgressBar::new_spinner()
        .with_style(
            ProgressStyle::with_template("{spinner:.blue} {wide_msg}").expect("valid template"),
        )
        .with_message(args.title.unwrap_or_else(|| {
            let words: Vec<_> = args
                .command
                .iter()
                .map(|word| word.to_string_lossy())
                .collect();
            words.join(" ")
        }));
    spinner.enable_steady_tick(INTERVAL);

    // Drained together: a child blocks once a pipe nobody reads is full.
    let stdout = child.stdout.take().map(collect);
    let stderr = child.stderr.take().map(collect);
    let status = child.wait();
    let held = [stdout, stderr].map(|reader| {
        reader.map_or_else(
            || Ok(Vec::new()),
            |reader| reader.join().expect("the reader does not panic"),
        )
    });
    // Before any `?`: a spinner left behind would mix with the error.
    spinner.finish_and_clear();

    let status = status.map_err(Failure::io("wait for the command"))?;
    let [stdout, stderr] = held;
    let read = || Failure::io("read the output of the command");
    replay(io::stdout(), &stdout.map_err(read())?)?;
    replay(io::stderr(), &stderr.map_err(read())?)?;
    Ok(exit_code(status))
}

fn collect(mut stream: impl Read + Send + 'static) -> thread::JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut held = Vec::new();
        stream.read_to_end(&mut held)?;
        Ok(held)
    })
}

fn replay(mut stream: impl Write, held: &[u8]) -> Result<(), Failure> {
    stream
        .write_all(held)
        .and_then(|()| stream.flush())
        .map_err(Failure::io("write the output of the command"))
}

#[cfg(unix)]
fn exit_code(status: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    // What a shell reports for the same command, so that Ctrl+C is 130 here too.
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or_default())
}

#[cfg(windows)]
fn exit_code(status: ExitStatus) -> i32 {
    const STATUS_CONTROL_C_EXIT: i32 = 0xC000_013A_u32 as i32;
    match status.code() {
        Some(STATUS_CONTROL_C_EXIT) => super::failure::CANCELLED,
        code => code.unwrap_or(4),
    }
}

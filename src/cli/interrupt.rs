//! Ctrl+C handling.
//!
//! choisir's own prompts read Ctrl+C as a key. It arrives as a signal during a
//! password, a progress bar or the instant between two keys, and the default
//! action would then end the process with the cursor hidden or echo off.

use super::failure::{CANCELLED, Failure};
use console::Term;

/// End with the cancelled exit code, leaving the terminal as it was found.
pub fn restore_terminal() -> Result<(), Failure> {
    #[cfg(unix)]
    let saved = saved::Modes::capture();
    handle(move || {
        #[cfg(unix)]
        if let Some(saved) = &saved {
            saved.restore();
        }
        let term = Term::stderr();
        if term.is_term() {
            let _ = term.show_cursor();
            // The shell prompt would otherwise continue the unanswered question.
            let _ = term.write_line("");
        }
        std::process::exit(CANCELLED);
    })
}

/// Outlive Ctrl+C: the child receives it too, and its exit code is the answer.
pub fn leave_to_child() -> Result<(), Failure> {
    handle(|| {})
}

fn handle(handler: impl FnMut() + Send + 'static) -> Result<(), Failure> {
    ctrlc::set_handler(handler).map_err(|error| {
        let source = match error {
            ctrlc::Error::System(source) => source,
            error => std::io::Error::other(error),
        };
        Failure::io("handle Ctrl+C")(source)
    })
}

#[cfg(unix)]
mod saved {
    use rustix::termios::{OptionalActions, Termios, tcgetattr, tcsetattr};
    use std::{
        fs::File,
        io::{IsTerminal, stdin},
        os::fd::{AsFd, OwnedFd},
    };

    pub struct Modes {
        terminal: OwnedFd,
        modes: Termios,
    }

    impl Modes {
        // The terminal console reads keys from: stdin, or the controlling terminal when choices are piped.
        pub fn capture() -> Option<Self> {
            let terminal = if stdin().is_terminal() {
                stdin().as_fd().try_clone_to_owned().ok()?
            } else {
                File::open("/dev/tty").ok()?.into()
            };
            let modes = tcgetattr(&terminal).ok()?;
            Some(Self { terminal, modes })
        }

        pub fn restore(&self) {
            // Nothing left to report to: the process is ending.
            let _ = tcsetattr(&self.terminal, OptionalActions::Now, &self.modes);
        }
    }
}

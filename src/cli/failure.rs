//! Everything that ends a command early, and the exit code scripts observe.

use miette::Diagnostic;
use std::io;
use thiserror::Error;

pub const CANCELLED: i32 = 130;

#[derive(Debug, Error, Diagnostic)]
pub enum Failure {
    #[error("cancelled")]
    Cancelled,
    #[error("{message}")]
    #[diagnostic(code(choisir::cli::usage), help("{help}"))]
    Usage { message: String, help: String },
    #[error("there is no interactive terminal to prompt on")]
    #[diagnostic(
        code(choisir::cli::terminal),
        help("Prompts are drawn on stderr: run in a terminal and do not redirect stderr.")
    )]
    NoTerminal,
    #[error("could not {action}")]
    #[diagnostic(
        code(choisir::cli::io),
        help("Check that the file, pipe or terminal is still available, then retry.")
    )]
    Io {
        action: String,
        #[source]
        source: io::Error,
    },
    #[error("could not run `{program}`")]
    #[diagnostic(
        code(choisir::cli::spawn),
        help("Check the command name, that it is installed and that it is executable.")
    )]
    Spawn {
        program: String,
        #[source]
        source: io::Error,
    },
    // The library's own diagnostics already say what failed and what to do.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Prompt(choisir::Error),
}

impl Failure {
    pub fn usage(message: impl Into<String>, help: impl Into<String>) -> Self {
        Self::Usage {
            message: message.into(),
            help: help.into(),
        }
    }

    pub fn io(action: impl Into<String>) -> impl FnOnce(io::Error) -> Self {
        let action = action.into();
        move |source| Self::Io { action, source }
    }

    // Documented in `--help` and the README: changing one breaks scripts.
    pub fn exit_code(&self) -> i32 {
        match self {
            // 1 is reserved for "No", so that no failure can be mistaken for an answer.
            Self::Usage { .. } => 2,
            Self::NoTerminal => 3,
            Self::Io { .. } | Self::Prompt(_) => 4,
            // The codes shells use for the same two situations.
            Self::Spawn { source, .. } if source.kind() == io::ErrorKind::NotFound => 127,
            Self::Spawn { .. } => 126,
            Self::Cancelled => CANCELLED,
        }
    }
}

impl From<choisir::Error> for Failure {
    fn from(error: choisir::Error) -> Self {
        use choisir::Error;
        // Reword what the library addresses to Rust callers: script authors have no `Term` or index.
        match error {
            Error::Cancelled => Self::Cancelled,
            Error::NotTerminal => Self::NoTerminal,
            Error::Empty => Self::usage("there are no choices", "Provide at least one choice."),
            Error::Configuration(message) | Error::InputConfiguration(message) => {
                Self::usage(message, "Check the limits, defaults and shortcuts.")
            }
            error => Self::Prompt(error),
        }
    }
}

impl From<dialoguer::Error> for Failure {
    fn from(error: dialoguer::Error) -> Self {
        let dialoguer::Error::IO(source) = error;
        match source.kind() {
            io::ErrorKind::NotConnected => Self::NoTerminal,
            io::ErrorKind::Interrupted => Self::Cancelled,
            _ => Self::io("read the password")(source),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_failure_shares_the_exit_code_of_an_answer() {
        let io = || io::Error::other("x");
        for failure in [
            Failure::Cancelled,
            Failure::usage("x", "x"),
            Failure::NoTerminal,
            Failure::io("x")(io()),
            Failure::Prompt(choisir::Error::Io(io())),
            Failure::Spawn {
                program: "x".into(),
                source: io(),
            },
        ] {
            assert!(!matches!(failure.exit_code(), 0 | 1), "{failure:?}");
        }
    }

    #[test]
    fn library_errors_keep_the_documented_exit_codes() {
        use choisir::Error;
        for (error, code) in [
            (Error::Cancelled, 130),
            (Error::NotTerminal, 3),
            (Error::Empty, 2),
            (Error::Configuration("x".into()), 2),
            (Error::InputConfiguration("x".into()), 2),
            (Error::Io(io::Error::other("x")), 4),
        ] {
            assert_eq!(Failure::from(error).exit_code(), code);
        }
    }
}

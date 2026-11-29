//! Actionable prompt diagnostics. Historical diagnostic codes remain stable.
use miette::Diagnostic;
use thiserror::Error;

/// Result returned by choisir prompts.
pub type Result<T> = std::result::Result<T, Error>;

/// Prompt failures. Cancellation is optional with `interact_opt`.
#[derive(Debug, Error, Diagnostic)]
#[non_exhaustive]
pub enum Error {
    /// The application could not suspend output or acquire its interaction resource.
    #[error("could not acquire the prompt lifecycle guard: {0}")]
    #[diagnostic(
        code(choisir::lifecycle::acquire),
        help(
            "Check the application's pause/acquisition callback and retry; finish acquisition before starting another prompt."
        )
    )]
    LifecycleAcquisition(String),
    /// A scripted widget needs another event, but its finite script is empty.
    #[cfg(feature = "testing")]
    #[error("scripted session exhausted before the widget completed")]
    #[diagnostic(
        code(choisir::testing::exhausted),
        help(
            "Add the missing acceptance/cancellation keys, accounting for validation retries and ignored keys."
        )
    )]
    ScriptExhausted,
    /// Script dimensions or fault rules are invalid.
    #[cfg(feature = "testing")]
    #[error("invalid scripted session configuration: {0}")]
    #[diagnostic(
        code(choisir::testing::configuration),
        help(
            "Use positive dimensions and 1-based operation occurrences with distinct failure targets."
        )
    )]
    ScriptConfiguration(String),
    /// An explicit script-consumption assertion found unread events.
    #[cfg(feature = "testing")]
    #[error("scripted session has {remaining} unread steps")]
    #[diagnostic(
        code(choisir::testing::remaining_steps),
        help("Use remaining steps in the next prompt, or remove events after early acceptance.")
    )]
    ScriptStepsRemaining {
        /// Number of unread key, resize and read-error steps.
        remaining: usize,
    },
    /// There are no options to display.
    #[error("the selection has no options")]
    #[diagnostic(code(choisir::selection::empty), help("Add at least one item."))]
    Empty,
    /// The builder configuration cannot be satisfied.
    #[error("invalid selection configuration: {0}")]
    #[diagnostic(
        code(choisir::selection::configuration),
        help("Check original item indices and selection bounds.")
    )]
    Configuration(String),
    /// Input constraints cannot be satisfied or a pattern cannot be compiled.
    #[error("invalid input configuration: {0}")]
    #[diagnostic(
        code(choisir::input::configuration),
        help(
            "Use ordered inclusive bounds with minimum <= maximum and, with regex enabled, a valid Rust regex pattern."
        )
    )]
    InputConfiguration(String),
    /// The user cancelled.
    #[error("prompt cancelled")]
    #[diagnostic(
        code(choisir::selection::cancelled),
        help("Retry the prompt or use interact_opt to handle cancellation.")
    )]
    Cancelled,
    /// Interactive input requires a terminal.
    #[error("prompt output is not an interactive terminal")]
    #[diagnostic(
        code(choisir::terminal::unattended),
        help("Run in a terminal, or pass an attended console::Term to interact_on.")
    )]
    NotTerminal,
    /// Reading, writing or restoring the terminal failed.
    #[error("terminal interaction failed: {0}")]
    #[diagnostic(
        code(choisir::error::io),
        help("Check terminal availability and retry.")
    )]
    Io(#[from] std::io::Error),
    /// A custom Dialoguer theme could not format a frame.
    #[error("Dialoguer theme formatting failed")]
    #[diagnostic(
        code(choisir::terminal::theme),
        help("Check the custom Theme implementation.")
    )]
    Theme(#[from] std::fmt::Error),
}

//! Actionable prompt diagnostics. Historical diagnostic codes remain stable.
use miette::Diagnostic;
use thiserror::Error;

/// Result returned by choisir prompts.
pub type Result<T> = std::result::Result<T, Error>;

/// Prompt failures. Cancellation is optional with `interact_opt`.
///
/// Display, Debug, source chains and miette reports retain detailed payloads for trusted
/// diagnostics. Use [`Self::kind`] for opt-in payload-free classification/formatting.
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

impl Error {
    /// Classify this error without inspecting payloads or invoking their formatting/source hooks.
    ///
    /// The returned kind owns no reference to this error and can be formatted independently.
    /// This does not redact the original error, its source chain, or any earlier error construction.
    ///
    /// ```
    /// use choisir::{Error, ErrorKind};
    /// fn public_message(error: &Error) -> &'static str {
    ///     match error.kind() {
    ///         ErrorKind::Cancelled => "The prompt was cancelled.",
    ///         ErrorKind::NotTerminal => "An interactive terminal is required.",
    ///         // Treat future kinds conservatively rather than assuming cancellation or success.
    ///         _ => "The prompt could not be completed.",
    ///     }
    /// }
    /// assert_eq!(public_message(&Error::Cancelled), "The prompt was cancelled.");
    /// ```
    pub const fn kind(&self) -> ErrorKind {
        // Keep this exhaustive: each new Error variant must make an explicit classification decision.
        match self {
            Self::LifecycleAcquisition(_) => ErrorKind::LifecycleAcquisition,
            #[cfg(feature = "testing")]
            Self::ScriptExhausted => ErrorKind::ScriptExhausted,
            #[cfg(feature = "testing")]
            Self::ScriptConfiguration(_) => ErrorKind::ScriptConfiguration,
            #[cfg(feature = "testing")]
            Self::ScriptStepsRemaining { .. } => ErrorKind::ScriptStepsRemaining,
            Self::Empty => ErrorKind::Empty,
            Self::Configuration(_) => ErrorKind::Configuration,
            Self::InputConfiguration(_) => ErrorKind::InputConfiguration,
            Self::Cancelled => ErrorKind::Cancelled,
            Self::NotTerminal => ErrorKind::NotTerminal,
            Self::Io(_) => ErrorKind::Io,
            Self::Theme(_) => ErrorKind::Theme,
        }
    }
}

/// A payload-free structural category returned by [`Error::kind`].
///
/// Display uses library-owned static text; Debug prints only the unit category.
/// Neither can format a configuration string, count, underlying I/O error or source.
/// Existing classifications are stable, but new kinds may appear: downstream matches
/// must use a conservative wildcard. English wording and numeric discriminants are
/// not serialization/protocol identifiers. Script kinds require feature `testing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// Application guard acquisition failed.
    LifecycleAcquisition,
    /// The option list is empty.
    Empty,
    /// Selection/layout builder configuration is invalid.
    Configuration,
    /// Input constraints or a pattern configuration are invalid, not a rejected answer.
    InputConfiguration,
    /// The user explicitly cancelled.
    Cancelled,
    /// Output is not an attended terminal.
    NotTerminal,
    /// Terminal I/O failed, regardless of the underlying kind or message.
    Io,
    /// A theme formatter failed.
    Theme,
    /// A finite script exhausted its events before completion; this is not cancellation.
    #[cfg(feature = "testing")]
    ScriptExhausted,
    /// Script dimensions or fault rules are invalid.
    #[cfg(feature = "testing")]
    ScriptConfiguration,
    /// An explicit assertion found unread script steps; no count is retained.
    #[cfg(feature = "testing")]
    ScriptStepsRemaining,
}

impl std::fmt::Display for ErrorKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::LifecycleAcquisition => "could not acquire the prompt lifecycle guard",
            Self::Empty => "the selection has no options",
            Self::Configuration => "invalid selection configuration",
            Self::InputConfiguration => "invalid input configuration",
            Self::Cancelled => "prompt cancelled",
            Self::NotTerminal => "prompt output is not an interactive terminal",
            Self::Io => "terminal interaction failed",
            Self::Theme => "Dialoguer theme formatting failed",
            #[cfg(feature = "testing")]
            Self::ScriptExhausted => "scripted session exhausted",
            #[cfg(feature = "testing")]
            Self::ScriptConfiguration => "invalid scripted session configuration",
            #[cfg(feature = "testing")]
            Self::ScriptStepsRemaining => "scripted session has unread steps",
        })
    }
}

//! The choisir binary: interactive prompts and progress for shell scripts.

mod cli;

use cli::{colors, failure::Failure};
use miette_console::{Backticks, ConsoleHandler};

fn main() {
    // Before anything is written, so that no output follows the detection of `console` itself.
    colors::apply();
    // Fails only if a handler is already installed, and nothing creates a report before this.
    let _ = ConsoleHandler::builder()
        .formatter(Backticks)
        .build()
        .install();
    let code = cli::run(colors::parse()).unwrap_or_else(|failure| {
        let code = failure.exit_code();
        // Cancelling is an answer, not a problem to explain: the exit code reports it.
        if !matches!(failure, Failure::Cancelled) {
            eprintln!("{:?}", miette::Report::new(failure));
        }
        code
    });
    // Not `ExitCode`: `spin` forwards Windows exit codes, which do not fit in a byte.
    std::process::exit(code);
}

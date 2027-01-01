//! The choisir binary: interactive prompts and progress for shell scripts.

mod cli;

use cli::{Cli, colors, failure::Failure};
use miette_console::{Backticks, ConsoleHandler};

fn main() {
    // Rather than `Cli::parse()`: help and argument errors then follow `--color` and `--no-color` too.
    let cli: Cli = console_colors::parse();
    // After parsing, which records the options, and before any prompt is drawn.
    colors::apply();
    // Fails only if a handler is already installed, and nothing creates a report before this.
    let _ = ConsoleHandler::builder()
        .formatter(Backticks)
        .build()
        .install();
    let code = cli::run(cli).unwrap_or_else(|failure| {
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

//! The choisir binary: interactive prompts and progress for scripts in any language.

mod cli;

use clap::Parser;
use cli::failure::Failure;

fn main() {
    let code = cli::run(cli::Cli::parse()).unwrap_or_else(|failure| {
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

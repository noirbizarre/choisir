//! One decision about colors for prompts, progress, help and errors.
//!
//! `console` and `clap` each read their own set of environment variables, so without this
//! the same variable would color one part of the output and not another.

use super::Cli;
use clap::{ColorChoice, CommandFactory, Parser};
use console_colors::{ColorLevel, Stream, detect_stream};

/// Replace the detection of `console`, which styles prompts and progress.
pub fn apply() {
    let stdout = detect_stream(Stream::Stdout);
    let stderr = detect_stream(Stream::Stderr);
    console::set_colors_enabled(stdout.has_color());
    console::set_colors_enabled_stderr(stderr.has_color());
    console::set_true_colors_enabled(stdout.level() == ColorLevel::TrueColor);
    console::set_true_colors_enabled_stderr(stderr.level() == ColorLevel::TrueColor);
}

/// Parse the arguments, or print help or an error and exit.
pub fn parse() -> Cli {
    Cli::try_parse().unwrap_or_else(|error| {
        // `clap` has one color setting for both streams, and only a failed parse tells which one it needs.
        let stream = if error.use_stderr() {
            Stream::Stderr
        } else {
            Stream::Stdout
        };
        let color = if detect_stream(stream).has_color() {
            ColorChoice::Always
        } else {
            ColorChoice::Never
        };
        // Parsed again because an error keeps the color setting of the command that created it.
        match Cli::command().color(color).try_get_matches() {
            Err(colored) => colored.exit(),
            // The same arguments fail again, but the types do not say so.
            Ok(_) => error.exit(),
        }
    })
}

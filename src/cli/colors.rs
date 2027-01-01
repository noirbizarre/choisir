//! One decision about colors for prompts, progress, help and errors.
//!
//! `console` reads its own set of environment variables and no option, so without this
//! `--no-color` would apply to help and errors but not to prompts.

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

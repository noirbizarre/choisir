//! Command-line arguments and dispatch.
//!
//! Private to the binary: nothing in the library knows a command exists.
//! Everything interactive is drawn on stderr, so stdout only ever carries results.

mod choices;
pub mod colors;
pub mod failure;
mod interrupt;
mod output;
mod progress;
mod prompts;
mod spin;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{Args, Parser, Subcommand, ValueEnum};
use console_colors::ColorArgs;
use std::{ffi::OsString, path::PathBuf};

// Palette colors rather than RGB, so that help follows the theme of the terminal.
const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Yellow.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::Yellow.on_default().effects(Effects::BOLD))
    .literal(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::Magenta.on_default());

// `clap` does not style this text, so the title repeats the header style of `STYLES`.
// The sequences are removed with the others when help has no color.
const EXIT_CODES: &str = "\
\x1b[1m\x1b[33mExit codes:\x1b[0m
  0    Accepted, or \"Yes\"
  1    \"No\" from confirm
  2    Invalid arguments, choices or progress updates
  3    No interactive terminal
  4    Terminal, input or output failure
  130  Cancelled

spin returns the exit code of the command it runs, or 126/127 when the
command cannot start.";

/// Interactive prompts, choices and progress for shell scripts.
///
/// Prompts are drawn on stderr. Results are written to stdout.
#[derive(Debug, Parser)]
#[command(name = "choisir", version, about, after_help = EXIT_CODES, styles = STYLES)]
pub struct Cli {
    // Never read: `console_colors::parse` records the choice for every detection.
    #[command(flatten)]
    pub color: ColorArgs,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Ask for one line of text or a number.
    Input(InputArgs),
    /// Ask for a secret without displaying it.
    Password(PasswordArgs),
    /// Ask a yes/no question, answered through the exit code.
    Confirm(ConfirmArgs),
    /// Choose one item.
    Select(SelectArgs),
    /// Choose any number of items.
    MultiSelect(MultiSelectArgs),
    /// Show a spinner while a command runs.
    ///
    /// Output the command writes to the terminal is displayed once it ends.
    /// Redirected output is not delayed.
    Spin(SpinArgs),
    /// Show a progress bar driven by lines on stdin.
    ///
    /// `12` moves to 12 and `+1` moves forward by 1. Text after the number is
    /// displayed beside the bar. The bar ends with the input.
    Progress(ProgressArgs),
}

/// Presentation shared by the prompts choisir draws itself.
#[derive(Debug, Args)]
pub struct Presentation {
    /// Explanation displayed with the question.
    #[arg(long, value_name = "TEXT")]
    pub help_text: Option<String>,
    /// Where to display the explanation.
    #[arg(long, value_name = "POSITION", default_value = "inline")]
    pub help_position: Position,
    /// Show the keyboard hints.
    ///
    /// By default they are shown only when a prompt has keys beyond Enter, Escape and the arrows.
    #[arg(long, conflicts_with = "hide_keys")]
    pub show_keys: bool,
    /// Hide the keyboard hints.
    #[arg(long)]
    pub hide_keys: bool,
    /// Clear the question once answered instead of leaving a summary.
    #[arg(long)]
    pub no_summary: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Position {
    Inline,
    Above,
    Below,
    Footer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum InputType {
    /// Any text.
    Text,
    /// A whole number.
    Integer,
    /// A number with an optional decimal part.
    Number,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Counter {
    None,
    Prompt,
    Footer,
}

#[derive(Debug, Args)]
pub struct InputArgs {
    /// The question.
    #[arg(short, long, value_name = "TEXT", default_value = "")]
    pub prompt: String,
    /// Kind of value to accept.
    #[arg(long = "type", value_name = "TYPE", default_value = "text")]
    pub kind: InputType,
    /// Value returned when the answer is left empty.
    #[arg(long, value_name = "VALUE", allow_hyphen_values = true)]
    pub default: Option<String>,
    /// Editable text the prompt starts with.
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    pub initial: Option<String>,
    /// Accept an empty answer.
    #[arg(long)]
    pub allow_empty: bool,
    /// Shortest text to accept, in characters.
    #[arg(long, value_name = "COUNT")]
    pub min_length: Option<usize>,
    /// Longest text to accept, in characters.
    #[arg(long, value_name = "COUNT")]
    pub max_length: Option<usize>,
    /// Regular expression the whole text must match.
    #[arg(long, value_name = "REGEX")]
    pub pattern: Option<String>,
    /// Smallest number to accept.
    #[arg(long, value_name = "NUMBER", allow_hyphen_values = true)]
    pub min: Option<String>,
    /// Largest number to accept.
    #[arg(long, value_name = "NUMBER", allow_hyphen_values = true)]
    pub max: Option<String>,
    /// Where to display the text length.
    #[arg(long, value_name = "POSITION", default_value = "none")]
    pub counter: Counter,
    #[command(flatten)]
    pub presentation: Presentation,
}

#[derive(Debug, Args)]
pub struct PasswordArgs {
    /// The question.
    #[arg(short, long, value_name = "TEXT", default_value = "Password")]
    pub prompt: String,
    /// Ask a second time, and start again when the answers differ.
    #[arg(long)]
    pub confirm: bool,
    /// The second question.
    #[arg(
        long,
        value_name = "TEXT",
        default_value = "Repeat password",
        requires = "confirm"
    )]
    pub confirm_prompt: String,
    /// Accept an empty answer.
    #[arg(long)]
    pub allow_empty: bool,
    /// Clear the question once answered instead of leaving a summary.
    #[arg(long)]
    pub no_summary: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Answer {
    Yes,
    No,
}

#[derive(Debug, Args)]
pub struct ConfirmArgs {
    /// The question.
    pub prompt: String,
    /// Answer accepted by Enter before any other key.
    #[arg(long, value_name = "ANSWER")]
    pub default: Option<Answer>,
    /// Require Enter after Y or N.
    #[arg(long)]
    pub wait_for_enter: bool,
    /// Place the buttons below the question.
    #[arg(long)]
    pub below: bool,
    #[command(flatten)]
    pub presentation: Presentation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum InputFormat {
    /// One choice per line.
    Lines,
    /// Choices ending with a null character.
    Null,
    /// A JSON array of texts, objects and sections.
    Json,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// One value per line.
    Lines,
    /// Values ending with a null character.
    Null,
    /// The value for select, an array of values for multi-select.
    Json,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Search {
    /// Typing does not filter.
    None,
    /// Keep the choices containing the typed text.
    Typeahead,
    /// Rank the choices containing the typed characters in order.
    Fuzzy,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum SearchIn {
    Label,
    Description,
    Both,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Descriptions {
    Below,
    Inline,
}

/// Everything select and multi-select have in common.
#[derive(Debug, Args)]
pub struct ChoiceArgs {
    /// The choices. Read from stdin when omitted.
    #[arg(value_name = "CHOICE", conflicts_with_all = ["input_file", "input_format"])]
    pub items: Vec<String>,
    /// The question.
    #[arg(short, long, value_name = "TEXT", default_value = "")]
    pub prompt: String,
    /// Read the choices from a file.
    #[arg(short = 'f', long, value_name = "PATH")]
    pub input_file: Option<PathBuf>,
    /// How to read the choices from stdin or a file.
    #[arg(long, value_name = "FORMAT", default_value = "lines")]
    pub input_format: InputFormat,
    /// Split each choice into a value, a label and a description. `\t` is a tab.
    #[arg(short, long, value_name = "TEXT", allow_hyphen_values = true)]
    pub delimiter: Option<String>,
    /// How to write the result.
    #[arg(short, long, value_name = "FORMAT", default_value = "lines")]
    pub output_format: OutputFormat,
    /// How typing filters the choices.
    #[arg(short, long, value_name = "MODE", default_value = "none")]
    pub search: Search,
    /// What typing searches.
    #[arg(long, value_name = "FIELD", default_value = "label")]
    pub search_in: SearchIn,
    /// Where to display descriptions.
    #[arg(long, value_name = "POSITION", default_value = "below")]
    pub descriptions: Descriptions,
    /// Move with j and k when search is off.
    #[arg(long)]
    pub vim: bool,
    /// Move one screen at a time with Page Up and Page Down.
    #[arg(long)]
    pub pages: bool,
    #[command(flatten)]
    pub presentation: Presentation,
}

#[derive(Debug, Args)]
pub struct SelectArgs {
    /// Value highlighted first.
    #[arg(long, value_name = "VALUE", allow_hyphen_values = true)]
    pub default: Option<String>,
    /// Display the choices beside the question.
    #[arg(long)]
    pub inline: bool,
    #[command(flatten)]
    pub choices: ChoiceArgs,
}

#[derive(Debug, Args)]
pub struct MultiSelectArgs {
    /// Value checked first. Repeat for several.
    #[arg(long, value_name = "VALUE", allow_hyphen_values = true)]
    pub selected: Vec<String>,
    /// Fewest choices to accept.
    #[arg(long, value_name = "COUNT")]
    pub min: Option<usize>,
    /// Most choices to accept.
    #[arg(long, value_name = "COUNT")]
    pub max: Option<usize>,
    /// Where to display the number of checked choices.
    #[arg(long, value_name = "POSITION", default_value = "none")]
    pub counter: Counter,
    #[command(flatten)]
    pub choices: ChoiceArgs,
}

#[derive(Debug, Args)]
pub struct SpinArgs {
    /// Text beside the spinner. Defaults to the command.
    #[arg(short, long, value_name = "TEXT")]
    pub title: Option<String>,
    /// The command to run, with its arguments.
    #[arg(
        value_name = "COMMAND",
        required = true,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    pub command: Vec<OsString>,
}

#[derive(Debug, Args)]
pub struct ProgressArgs {
    /// Number of steps to complete. Only the count is displayed when omitted.
    #[arg(long, value_name = "COUNT")]
    pub total: Option<u64>,
    /// Text before the bar.
    #[arg(short, long, value_name = "TEXT", default_value = "")]
    pub title: String,
    /// Clear the bar at the end.
    #[arg(long)]
    pub clear: bool,
}

/// Run a command and return the exit code of the process.
pub fn run(cli: Cli) -> Result<i32, failure::Failure> {
    match cli.command {
        Command::Input(args) => prompts::input(args),
        Command::Password(args) => prompts::password(args),
        Command::Confirm(args) => prompts::confirm(args),
        Command::Select(args) => prompts::select(args),
        Command::MultiSelect(args) => prompts::multi_select(args),
        Command::Spin(args) => spin::run(args),
        Command::Progress(args) => progress::run(args),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_command_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn spin_leaves_the_options_of_its_command_alone() {
        for arguments in [
            &[
                "choisir", "spin", "--title", "T", "--", "ls", "--title", "x",
            ][..],
            &["choisir", "spin", "--title", "T", "ls", "--title", "x"],
        ] {
            let Command::Spin(args) = Cli::parse_from(arguments).command else {
                panic!("not spin");
            };
            assert_eq!(args.title.as_deref(), Some("T"));
            assert_eq!(args.command, ["ls", "--title", "x"]);
        }
    }

    #[test]
    fn choices_given_twice_are_rejected() {
        for extra in [["--input-file", "x"], ["--input-format", "json"]] {
            let arguments = ["choisir", "select", "a"].into_iter().chain(extra);
            assert!(Cli::try_parse_from(arguments).is_err());
        }
    }
}

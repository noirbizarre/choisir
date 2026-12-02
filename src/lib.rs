//! Typed terminal input, selections and button confirmations that complement Dialoguer.
//!
//! Values need neither `Clone` nor `Display`: labels and descriptions are independent.
//! Dialoguer supplies password prompts and themes; choisir supplies [`Input`], selections and [`Confirm`] buttons.
//! The default [`theme::MinimalTheme`] uses bold questions with a blue `›`,
//! answered questions with a blue `·`, yellow focus markers, and green values.
//! Its styles can be customized, or any Dialoguer theme supplied.
//! [`theme::ThemeDecorator`] forwards supported Dialoguer hooks exactly with focused overrides.
//! Widget `display_text` builders rewrite sanitized logical [`theme::DisplayRole`] content
//! before layout/highlighting, never stored values, search sources or live editable text.
//!
//! ```no_run
//! use choisir::{Select, SearchMode};
//! let port = Select::new().with_prompt("Port")
//!     .item(8080_u16, "Development").item(443, "Production")
//!     .search(SearchMode::Typeahead).interact()?;
//! # Ok::<(), choisir::Error>(())
//! ```
//!
//! Search is disabled by default. Enable Cargo feature `fuzzy` for Frizbee matching.
//! For selections, Up/Down wrap; Enter confirms. Escape clears a query, then cancels; Ctrl+C cancels.
//! MultiSelect reserves Space for toggling and Ctrl+A for global inversion (Home is
//! an alias because console cannot distinguish them on Unix). Tab/Ctrl+I is ignored.
//! Search matches labels by default; [`SearchFields`] opts into descriptions or both fields.
//! MultiSelect cannot insert spaces into its query.
//! Matches are highlighted in yellow; the query has no separate input row.
//! MultiSelect hides its counter by default; use [`MultiSelect::counter`] to place
//! it beside the prompt or before footer keybindings. Constraint errors remain visible.
//! Selection `interact_opt` reports cancellation as `None`; `interact` returns [`Error::Cancelled`].
//! [`Error::kind`] returns a payload-free [`ErrorKind`] for conservative reporting;
//! the original Error and its detailed diagnostic/source formatting remain unchanged.
//! [`Confirm`] mirrors Dialoguer's boolean API and additionally supports arrows.
//! Its strict interaction ignores Escape/Q; optional interaction allows cancellation.
//! [`ConfirmPosition::Below`] places its controls below the heading and Below context,
//! with or without help. Inline is the default; MinimalTheme keeps the button pair together
//! when it can fit an empty row, moving both to the next row on overflow.
//! Custom confirmation formatters must preserve the layout-owned newline/boundary for Below placement.
//! [`Select::inline`] renders small choice sets beside the question with Left/Right
//! navigation. [`Select::shortcuts`] binds ASCII keys to immediately confirm original
//! item indices when search is disabled (for example, Y/N for a `Select<bool>`).
//! [`SelectItem`] definitions keep keys attached through application-side omission/reordering;
//! [`Select::choices`] resolves indices and validates their combination with positional bindings.
//! Optional j/k navigation is effective only without search. PageUp/PageDown can make
//! clamped focus jumps using the rendered option-row budget, independently of Vim/search.
//! Filtering and paging retain hidden checks and original-order MultiSelect results.
//!
//! All four widgets accept `with_help` and `layout` with [`PromptLayout`]. Help is
//! dimmed on the question line by default; [`ContextPosition`] moves or hides help,
//! keyboard hints and optional constraint guidance. Summaries contain only the
//! question and accepted values. [`HeadingOverflow`] controls wrapping, while
//! [`PromptLayout::legacy`] provides above-question help and truncating headings.
//! All widgets report accepted answers by default. [`Select::report`] and [`MultiSelect::report`]
//! can disable that output, matching Confirm/Input: the complete frame is still cleared,
//! and disabled accepted-summary theme hooks are never invoked.
//! Structured option descriptions use [`DescriptionPosition`] in the same layout:
//! Below by default, or Inline with label-first ellipsis. Descriptions are dimmed,
//! excluded from search by default and always omitted from accepted summaries.
//! Opt-in description matches are highlighted without changing original option identity.
//!
//! [`Input`] parses typed values with [`std::str::FromStr`], with no Clone or Display bound.
//! Only configuring a typed default or value bound requires ToString. Its dim ghost preview stays outside
//! the buffer: typing replaces it and clearing restores it. Empty Enter validates and returns
//! the original default; without one, [`Input::allow_empty`] controls empty submission.
//! Whitespace remains literal input. [`Input::with_initial_text`] sets actual editable prefill.
//! Mutable Dialoguer validators run in registration order after parsing, or on the original default.
//! Left/Right/Home/End and deletion operate on graphemes; long drafts scroll horizontally.
//! Escape/Ctrl+C cancel (None for optional interaction); Q/Space are text and Tab is ignored.
//! [`InputPosition::Auto`] places editing below headings with visible help, inline otherwise.
//! [`DefaultDisplay::Hint`] selects theme-owned default hints instead of ghosts.
//! Input has inclusive [`Input::min_value`]/[`Input::max_value`] constraints, and String inputs
//! have grapheme-length limits and optional [`Input::counter`] displays. Built-ins run on Enter
//! before custom validators. Feature `regex` enables whole-string pattern constraints.
//! Constraint guidance uses [`PromptLayout::constraint_hints_position`] and is hidden by default.
//! Custom input formatters must preserve layout-owned newlines for exact Below placement.
//!
//! Feature `testing` exposes finite semantic-key/resize scripts through `testing::ScriptSession`.
//! Scripted interactions run the same widget validation, rendering, extraction and cleanup as terminals,
//! with owned frame/operation transcripts and deterministic I/O fault injection. They do not emulate
//! terminal attributes, signals or stream routing; keep real-terminal coverage for those behaviors.
//!
//! [`PromptSession`] acquires an application RAII guard once after builder preflight/attendance,
//! holding it through retries, reporting and cleanup attempts. Attach it through each widget's
//! `prompt_session` builder to suspend external progress without a library-specific dependency.

#![warn(missing_docs)]

mod backend;
mod confirm;
pub mod error;
mod input;
mod interaction;
mod keyboard;
mod layout;
mod lifecycle;
mod render;
mod search;
mod state;
#[cfg(feature = "testing")]
pub mod testing;
pub mod theme;
mod widgets;

pub use confirm::Confirm;
pub use error::{Error, ErrorKind, Result};
pub use input::Input;
pub use layout::{
    ConfirmPosition, ContextPosition, DefaultDisplay, DescriptionPosition, HeadingOverflow,
    InputPosition, PromptLayout,
};
pub use lifecycle::PromptSession;
pub use render::CounterPosition;
pub use state::{SearchFields, SearchMode};
pub use widgets::{
    MultiSelect, MultiSelectItem, MultiSelectRow, RowSpan, Select, SelectItem, SelectionState,
};

#[cfg(test)]
mod tests;

//! Typed terminal selections that complement Dialoguer.
//!
//! Values need neither `Clone` nor `Display`: labels and descriptions are independent.
//! Standard prompts belong to Dialoguer; progress belongs to the consuming application.
//! The default [`theme::MinimalTheme`] uses white-bold questions with a blue `›`,
//! answered questions with a blue `·`, yellow focus markers, and green values.
//! Its styles can be customized, or any Dialoguer theme supplied.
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
//! Up/Down wrap; Enter confirms. Escape clears a query, then cancels; Ctrl+C cancels.
//! MultiSelect reserves Space for toggling and Ctrl+A for global inversion (Home is
//! an alias because console cannot distinguish them on Unix). Tab/Ctrl+I is ignored.
//! Search matches labels only. MultiSelect cannot insert spaces into its query.
//! Matches are highlighted in yellow; the query has no separate input row.
//! MultiSelect hides its counter by default; use [`MultiSelect::counter`] to place
//! it beside the prompt or before footer keybindings. Constraint errors remain visible.
//! `interact_opt` reports cancellation as `None`; `interact` returns [`Error::Cancelled`].

#![warn(missing_docs)]

pub mod error;
mod interaction;
mod keyboard;
mod render;
mod search;
mod state;
pub mod theme;
mod widgets;

pub use error::{Error, Result};
pub use render::CounterPosition;
pub use state::SearchMode;
pub use widgets::{MultiSelect, Select};

#[cfg(test)]
mod tests;

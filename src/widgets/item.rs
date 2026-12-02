/// An owned Select item whose shortcut travels with its value, label and description.
///
/// Filter or reorder complete definitions before passing them to [`crate::Select::choices`].
/// Values need no Clone, Display or Eq implementation. Defaults still use final input indices.
pub struct SelectItem<T> {
    pub(super) value: T,
    pub(super) label: String,
    pub(super) description: Option<String>,
    pub(super) shortcut: Option<char>,
}

impl<T> SelectItem<T> {
    /// Own a value and an independent display label.
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            description: None,
            shortcut: None,
        }
    }

    /// Attach contextual text, excluded from summaries and from label-only search.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set a case-insensitive immediate-submit key; replaces this definition's previous key.
    /// Keys require disabled search and are validated with all other bindings before interaction.
    pub fn shortcut(mut self, key: char) -> Self {
        self.shortcut = Some(key);
        self
    }
}

/// A value-bearing leaf or a structural section in a multiple selection.
/// Sections toggle all their children, including children hidden by search.
/// Only leaf values are returned, in their original order.
pub enum MultiSelectItem<T> {
    /// An independent value and label.
    Item(SelectItem<T>),
    /// A named section containing leaves (not recursively nested sections).
    Section {
        /// Display/search label of the structural row.
        label: String,
        /// Owned leaf definitions; shortcuts are rejected before interaction.
        children: Vec<SelectItem<T>>,
    },
}

impl<T> MultiSelectItem<T> {
    /// Create a selectable leaf without requiring traits on its value.
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self::Item(SelectItem::new(value, label))
    }

    /// Create a structural section. Empty sections remain unchecked and do not toggle.
    pub fn section(
        label: impl Into<String>,
        children: impl IntoIterator<Item = SelectItem<T>>,
    ) -> Self {
        Self::Section {
            label: label.into(),
            children: children.into_iter().collect(),
        }
    }
}

/// Derived checkbox state. Sections never own independent selection bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionState {
    /// No selected leaves.
    Unchecked,
    /// Some, but not all, section leaves are selected.
    Mixed,
    /// The leaf, or every leaf in a nonempty section, is selected.
    Checked,
}

/// Identity and sanitized label supplied to an opt-in multiple-selection row renderer.
pub struct MultiSelectRow<'a> {
    /// Original flattened row index; filtering never changes identity.
    pub index: usize,
    /// Sanitized display label, before search highlighting.
    pub label: &'a str,
    /// Derived leaf/section state.
    pub selection: SelectionState,
    /// Whether this row owns keyboard focus.
    pub active: bool,
    /// Whether the row is structural rather than value-bearing.
    pub section: bool,
}

/// An independently styled plain-text row fragment.
/// Text is sanitized before rendering; styles cannot bleed into neighboring spans.
pub struct RowSpan {
    /// Logical plain text; terminal controls are removed by the renderer.
    pub text: String,
    /// Console style (terminal/color detection remains enabled).
    pub style: console::Style,
    /// Highlight query matches across the concatenated text of enabled spans (does not change filtering).
    pub highlight: bool,
}

impl RowSpan {
    /// Create a styled fragment, without accepting embedded ANSI as styling.
    pub fn new(text: impl Into<String>, style: console::Style) -> Self {
        Self {
            text: text.into(),
            style,
            highlight: false,
        }
    }

    /// Highlight label matches while leaving contextual spans unchanged.
    pub fn highlight_matches(mut self) -> Self {
        self.highlight = true;
        self
    }
}

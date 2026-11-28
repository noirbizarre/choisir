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

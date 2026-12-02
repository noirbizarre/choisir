use crate::{
    CounterPosition, Error, PromptLayout, Result, SearchFields, SearchMode,
    backend::{Backend, PromptKind, PromptScope},
    interaction,
    layout::PromptMetadata,
    lifecycle::{self, LifecycleRef, PromptSession},
    render::RenderContext,
    state::{Item, State, validate, validate_shortcuts},
    theme::{DEFAULT_THEME, DisplayRole, display::DisplayText},
};
use console::Term;
use dialoguer::theme::Theme;

mod item;
pub use item::{MultiSelectItem, MultiSelectRow, RowSpan, SelectItem, SelectionState};

struct Options<'a, T> {
    // Structural rows have no application value; flat widgets always store Some.
    items: Vec<Item<Option<T>>>,
    groups: Vec<std::ops::Range<usize>>,
    row_renderer: Option<crate::state::RowRenderer>,
    prompt: PromptMetadata,
    layout: PromptLayout,
    theme: &'a dyn Theme,
    search: SearchMode,
    default: usize,
    defaults: Vec<usize>,
    min: usize,
    max: usize,
    counter: CounterPosition,
    inline: bool,
    shortcuts: Vec<(char, usize)>,
    item_shortcuts: Vec<(char, usize)>,
    vim_navigation: bool,
    page_navigation: bool,
    search_fields: SearchFields,
    report: bool,
    display_text: DisplayText<'a>,
    lifecycle: LifecycleRef<'a>,
}

impl<T> Default for Options<'_, T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            groups: Vec::new(),
            row_renderer: None,
            prompt: PromptMetadata::default(),
            layout: PromptLayout::default(),
            theme: &DEFAULT_THEME,
            search: SearchMode::Disabled,
            default: 0,
            defaults: Vec::new(),
            min: 0,
            max: usize::MAX,
            counter: CounterPosition::None,
            inline: false,
            shortcuts: Vec::new(),
            item_shortcuts: Vec::new(),
            vim_navigation: false,
            page_navigation: false,
            search_fields: SearchFields::Label,
            report: true,
            display_text: None,
            lifecycle: None,
        }
    }
}

impl<T> Options<'_, T> {
    fn state(&mut self, multiple: bool) -> Result<State> {
        if multiple && !self.item_shortcuts.is_empty() {
            return Err(Error::Configuration(
                "item shortcuts require single selection; remove shortcuts from MultiSelect leaves"
                    .into(),
            ));
        }
        if self
            .defaults
            .iter()
            .any(|index| self.groups.iter().any(|group| group.start == *index))
        {
            return Err(Error::Configuration(
                "defaults must name leaf row indices, not section headers".into(),
            ));
        }
        for &i in &self.defaults {
            if let Some(item) = self.items.get_mut(i) {
                item.selected = true;
            }
        }
        validate(
            &self.items,
            self.default,
            &self.defaults,
            self.min,
            self.max,
        )?;
        let leaves = self.items.len() - self.groups.len();
        if self.min > leaves {
            return Err(Error::Configuration(
                "selection minimum exceeds the number of leaf options".into(),
            ));
        }
        let shortcuts: Vec<_> = self
            .item_shortcuts
            .iter()
            .chain(&self.shortcuts)
            .copied()
            .collect();
        validate_shortcuts(self.items.len(), self.search, &shortcuts)?;
        if self.vim_navigation
            && self.search == SearchMode::Disabled
            && let Some((key, _)) = shortcuts
                .iter()
                .find(|(key, _)| matches!(key.to_ascii_lowercase(), 'j' | 'k'))
        {
            return Err(Error::Configuration(format!(
                "shortcut '{key}' conflicts with Vim navigation; change the key or disable Vim navigation"
            )));
        }
        let mut state = State::new(
            &self.items,
            self.search,
            multiple,
            self.min,
            self.max.min(leaves),
            self.default,
        );
        state.inline = self.inline;
        state.shortcuts = shortcuts;
        state.vim_navigation = self.vim_navigation;
        state.page_navigation = self.page_navigation;
        state.search_fields = self.search_fields;
        state.groups = self.groups.clone();
        state.row_renderer = self.row_renderer.clone();
        Ok(state)
    }
}

/// An owned, typed single selection. Builders consume and return `self`.
///
/// No trait bounds are required on the value. The default highlight is the first
/// input item. Enter does nothing when filtering leaves no results.
pub struct Select<'a, T> {
    options: Options<'a, T>,
}
/// An owned, typed multiple selection, returned in original input order.
///
/// By default nothing is checked and zero selections are allowed. Space toggles
/// the highlight; Ctrl+A (also Home on Unix) inverts every option, including hidden
/// results. Inversion may exceed the maximum, but confirmation then requires correction.
/// The counter is hidden by default; [`Self::counter`] places it beside the prompt or in the footer.
///
/// ```no_run
/// use choisir::MultiSelect;
/// let enabled = MultiSelect::new().with_prompt("Services")
///     .items([(1, "API"), (2, "Worker"), (3, "Metrics")])
///     .defaults(&[0]).min(1).max(2).interact_opt()?;
/// # Ok::<(), choisir::Error>(())
/// ```
pub struct MultiSelect<'a, T> {
    options: Options<'a, T>,
}

// Both widgets deliberately expose identical option and interaction conventions.
macro_rules! shared {
    ($widget:ident, $output:ty, $multiple:expr) => {
        impl<T> Default for $widget<'_, T> {
            fn default() -> Self {
                Self {
                    options: Options::default(),
                }
            }
        }
        impl<'a, T> $widget<'a, T> {
            /// Construct an empty widget with MinimalTheme and search disabled.
            pub fn new() -> Self {
                <Self as Default>::default()
            }
            /// Set the prompt displayed above the options.
            pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
                self.options.prompt.question = prompt.into();
                self
            }
            /// Add prompt-level help, dimmed inline by default. Not searched or repeated in the answer.
            /// Empty or sanitized-whitespace-only help creates no separator or additional row.
            pub fn with_help(mut self, help: impl Into<String>) -> Self {
                self.options.prompt.help = Some(help.into());
                self
            }
            /// Configure contextual placement, styling, wrapping and keyboard hints.
            pub fn layout(mut self, layout: PromptLayout) -> Self {
                self.options.layout = layout;
                self
            }
            /// Reuse any Dialoguer theme.
            pub fn with_theme(mut self, theme: &'a dyn Theme) -> Self {
                self.options.theme = theme;
                self
            }
            /// Add an owned value and an independent label.
            pub fn item(mut self, value: T, label: impl Into<String>) -> Self {
                self.options.items.push(Item {
                    value: Some(value),
                    label: label.into(),
                    description: None,
                    selected: false,
                });
                self
            }
            /// Add an option with contextual description (not searched by default).
            /// Placement, style and separator are controlled by [`PromptLayout`].
            /// Descriptions are omitted from accepted summaries.
            pub fn item_with_description(
                mut self,
                value: T,
                label: impl Into<String>,
                description: impl Into<String>,
            ) -> Self {
                self.options.items.push(Item {
                    value: Some(value),
                    label: label.into(),
                    description: Some(description.into()),
                    selected: false,
                });
                self
            }
            /// Append values and labels in iterator order.
            pub fn items<L: Into<String>>(
                mut self,
                items: impl IntoIterator<Item = (T, L)>,
            ) -> Self {
                for (value, label) in items {
                    self = self.item(value, label);
                }
                self
            }
            /// Choose disabled, substring typeahead, or feature-gated fuzzy search.
            /// Matches are highlighted in yellow; there is no separate search field.
            pub fn search(mut self, search: SearchMode) -> Self {
                self.options.search = search;
                self
            }
            /// Choose searchable option fields independently of the search algorithm and description layout.
            /// The whole query matches either enabled field; summaries always use labels only.
            pub fn search_fields(mut self, fields: SearchFields) -> Self {
                self.options.search_fields = fields;
                self
            }
            /// Enable lowercase j/k navigation with search disabled (default: false).
            /// With search enabled, j/k remain query text; conflicting shortcuts are configuration errors.
            pub fn vim_navigation(mut self, enabled: bool) -> Self {
                self.options.vim_navigation = enabled;
                self
            }
            /// Enable clamped PageUp/PageDown jumps by the rendered option-body row budget (default: false).
            /// Description/theme rows count toward page size. Actual horizontal inline layouts ignore paging.
            pub fn page_navigation(mut self, enabled: bool) -> Self {
                self.options.page_navigation = enabled;
                self
            }
            /// Report the accepted answer after cleanup (default: true).
            /// False still clears the full frame and returns the same values, but never
            /// formats or writes an accepted summary. Cancellation behavior is unchanged.
            pub fn report(mut self, report: bool) -> Self {
                self.options.report = report;
                self
            }
            /// Transform logical display copies before styling/layout, without changing search sources or values.
            /// Both callback input/output are sanitized plain text. Results must be predictable across redraws
            /// and page measurements. Help, descriptions and renderer-owned structure are not passed in.
            pub fn display_text(
                mut self,
                transform: &'a dyn Fn(DisplayRole, &str) -> String,
            ) -> Self {
                self.options.display_text = Some(transform);
                self
            }
            /// Acquire this application's guard after preflight and keep it through cleanup/reporting.
            /// The shared policy applies to normal, explicit-terminal and scripted interactions alike.
            pub fn prompt_session(mut self, session: &'a PromptSession<'_>) -> Self {
                self.options.lifecycle = Some(session);
                self
            }
            /// Interact on stderr. Cancellation returns Error::Cancelled.
            ///
            /// # Errors
            /// Returns configuration, lifecycle-acquisition, terminal, formatting or cancellation errors.
            pub fn interact(self) -> Result<$output> {
                self.interact_on(&Term::buffered_stderr())
            }
            /// Interact on stderr; cancellation returns None.
            ///
            /// # Errors
            /// Returns configuration, lifecycle-acquisition, terminal or theme errors.
            pub fn interact_opt(self) -> Result<Option<$output>> {
                self.interact_on_opt(&Term::buffered_stderr())
            }
            /// Interact on a console terminal. Cancellation returns Error::Cancelled.
            ///
            /// # Errors
            /// Returns configuration, lifecycle-acquisition, terminal, formatting or cancellation errors.
            pub fn interact_on(self, term: &Term) -> Result<$output> {
                self.interact_on_opt(term)?.ok_or(Error::Cancelled)
            }
            /// Interact on a console terminal; cancellation returns None.
            ///
            /// # Errors
            /// Rejects invalid configuration/nonterminals and propagates lifecycle acquisition or I/O/theme failures.
            pub fn interact_on_opt(self, term: &Term) -> Result<Option<$output>> {
                self.interact_backend(term)
            }

            /// Run the actual widget with a finite semantic script (requires feature `testing`).
            /// # Errors
            /// Returns configuration, lifecycle-acquisition, I/O/theme, script-exhaustion or cancellation errors.
            #[cfg(feature = "testing")]
            pub fn interact_with_session(
                self,
                session: &mut crate::testing::ScriptSession,
            ) -> Result<$output> {
                self.interact_backend(session)?.ok_or(Error::Cancelled)
            }

            /// Run a scripted interaction, returning None on optional cancellation.
            /// # Errors
            /// Returns configuration, lifecycle-acquisition, I/O/theme or script-exhaustion errors.
            #[cfg(feature = "testing")]
            pub fn interact_with_session_opt(
                self,
                session: &mut crate::testing::ScriptSession,
            ) -> Result<Option<$output>> {
                self.interact_backend(session)
            }

            pub(crate) fn interact_backend(self, backend: &dyn Backend) -> Result<Option<$output>> {
                let _prompt = PromptScope::new(
                    backend,
                    if $multiple {
                        PromptKind::MultiSelect
                    } else {
                        PromptKind::Select
                    },
                );
                let mut o = self.options;
                let mut state = o.state($multiple)?;
                let context = RenderContext {
                    display_text: o.display_text,
                    report: o.report,
                    prompt: &o.prompt,
                    layout: &o.layout,
                    theme: o.theme,
                    counter: o.counter,
                };
                lifecycle::with_guard(backend, o.lifecycle, || {
                    if !interaction::run(backend, &o.items, &mut state, &context)? {
                        return Ok(None);
                    }
                    Ok(Some(Self::extract(o.items, &state)))
                })
            }
        }
    };
}
shared!(Select, T, false);
shared!(MultiSelect, Vec<T>, true);

impl<T> Select<'_, T> {
    /// Append a complete owned item definition. Its shortcut resolves to its insertion index automatically.
    pub fn choice(mut self, item: SelectItem<T>) -> Self {
        // Builders only append: future internal item removal/reordering must regenerate these associations.
        if let Some(key) = item.shortcut {
            self.options
                .item_shortcuts
                .push((key, self.options.items.len()));
        }
        self.options.items.push(Item {
            value: Some(item.value),
            label: item.label,
            description: item.description,
            selected: false,
        });
        self
    }

    /// Append complete definitions in iterator order, after any application-side filtering/reordering.
    pub fn choices(mut self, items: impl IntoIterator<Item = SelectItem<T>>) -> Self {
        for item in items {
            self = self.choice(item);
        }
        self
    }

    /// Append an owned value/label with a case-insensitive immediate-submit shortcut.
    pub fn item_with_shortcut(self, value: T, label: impl Into<String>, key: char) -> Self {
        self.choice(SelectItem::new(value, label).shortcut(key))
    }

    /// Render a small set of choices as inline buttons beside the question.
    /// Left/Right and Up/Down navigate; Enter confirms. Nonempty descriptions (even
    /// with `DescriptionPosition::Inline`), multiline
    /// themes or insufficient width fall back to the regular vertical layout.
    /// The theme's select-item formatter supplies each button's content.
    pub fn inline(mut self) -> Self {
        self.options.inline = true;
        self
    }

    /// Bind case-insensitive ASCII keys to original item indices for immediate confirmation.
    /// Search must be disabled. Keys must be printable, non-whitespace and unique
    /// ignoring case. Invalid bindings produce a configuration error on interaction.
    /// Replaces positional bindings only; item-associated bindings remain and duplicate keys are errors.
    ///
    /// ```no_run
    /// let answer = choisir::Select::new().with_prompt("Continue?")
    ///     .items([(true, "Yes"), (false, "No")]).default(1).inline()
    ///     .shortcuts(&[('y', 0), ('n', 1)]).interact()?;
    /// # Ok::<(), choisir::Error>(())
    /// ```
    pub fn shortcuts(mut self, shortcuts: &[(char, usize)]) -> Self {
        self.options.shortcuts = shortcuts.to_vec();
        self
    }

    /// Highlight an original input index initially (default: zero).
    pub fn default(mut self, index: usize) -> Self {
        self.options.default = index;
        self
    }
    fn extract(items: Vec<Item<Option<T>>>, state: &State) -> T {
        items
            .into_iter()
            .nth(
                state
                    .active
                    .expect("accepted single selection has an active item"),
            )
            .unwrap()
            .value
            .expect("single selection has no structural rows")
    }
}
impl<T> MultiSelect<'_, T> {
    /// Append a leaf or one-level section. Defaults address flattened row indices,
    /// including structural rows, but may only preselect leaf indices.
    pub fn choice(mut self, item: MultiSelectItem<T>) -> Self {
        match item {
            MultiSelectItem::Item(item) => {
                // Reused SelectItem definitions must not silently discard unsupported shortcuts.
                if let Some(key) = item.shortcut {
                    self.options
                        .item_shortcuts
                        .push((key, self.options.items.len()));
                }
                self.options.items.push(Item {
                    value: Some(item.value),
                    label: item.label,
                    description: item.description,
                    selected: false,
                });
            }
            MultiSelectItem::Section { label, children } => {
                let start = self.options.items.len();
                self.options.items.push(Item {
                    value: None,
                    label,
                    description: None,
                    selected: false,
                });
                for child in children {
                    self = self.choice(MultiSelectItem::Item(child));
                }
                self.options.groups.push(start..self.options.items.len());
            }
        }
        self
    }

    /// Append owned definitions in original order.
    pub fn choices(mut self, items: impl IntoIterator<Item = MultiSelectItem<T>>) -> Self {
        for item in items {
            self = self.choice(item);
        }
        self
    }

    /// Render complete rows as independently styled, sanitized plain-text spans.
    /// The callback owns checkbox/focus markers; descriptions remain separately composed.
    /// Labels are highlighted inside matching spans, restoring each span's style afterward.
    /// Summaries and filtering still use the original labels, not callback output.
    pub fn render_item(
        mut self,
        render: impl Fn(MultiSelectRow<'_>) -> Vec<RowSpan> + Send + Sync + 'static,
    ) -> Self {
        self.options.row_renderer = Some(std::sync::Arc::new(render));
        self
    }
    /// Choose a counter beside the question, before footer keybindings, or hidden (default).
    /// Constraint errors remain visible regardless of placement.
    pub fn counter(mut self, position: CounterPosition) -> Self {
        self.options.counter = position;
        self
    }
    /// Preselect flattened original row indices. Section headers consume indices,
    /// but only leaves may be preselected. Repeated indices are idempotent.
    ///
    /// Invalid indices or a count above the maximum fail before terminal interaction.
    /// A count below the minimum is allowed so the user can add selections.
    pub fn defaults(mut self, indices: &[usize]) -> Self {
        self.options.defaults = indices.to_vec();
        self
    }
    /// Require at least this many selected leaves before confirmation (default: zero).
    /// Section headers do not count. Impossible bounds produce a configuration error on interaction.
    pub fn min(mut self, count: usize) -> Self {
        self.options.min = count;
        self
    }
    /// Limit selected leaves (default: all leaves). Section headers do not count.
    /// Global inversion may exceed this until corrected. A maximum larger than the
    /// leaf count is allowed and effectively capped at that count.
    pub fn max(mut self, count: usize) -> Self {
        self.options.max = count;
        self
    }
    fn extract(items: Vec<Item<Option<T>>>, state: &State) -> Vec<T> {
        items
            .into_iter()
            .zip(&state.selected)
            .filter_map(|(i, selected)| if *selected { i.value } else { None })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use console::Key;

    struct Token(u32);

    fn grouped_options() -> Options<'static, Token> {
        MultiSelect::new()
            .choice(MultiSelectItem::section(
                "User",
                [
                    SelectItem::new(Token(1), "Email"),
                    SelectItem::new(Token(2), "Name"),
                ],
            ))
            .item(Token(3), "Other")
            .search(SearchMode::Typeahead)
            .options
    }

    #[test]
    fn section_toggles_hidden_leaves_and_individual_changes_derive_partial_state() {
        use crate::keyboard::Action;
        let mut options = grouped_options();
        let mut state = options.state(true).unwrap();
        for character in "Email".chars() {
            state.apply(Action::Text(character), &options.items);
        }
        assert_eq!(state.visible, [0, 1]);
        state.apply(Action::Toggle, &options.items);
        assert_eq!(state.selected, [false, true, true, false]);
        assert_eq!(state.count(), 2);
        state.apply(Action::Move(1), &options.items);
        state.apply(Action::Toggle, &options.items);
        assert_eq!(state.selection(0), SelectionState::Mixed);
        assert_eq!(state.count(), 1);
        state.apply(Action::Move(-1), &options.items);
        state.apply(Action::Toggle, &options.items);
        assert_eq!(state.selection(0), SelectionState::Checked);
        state.apply(Action::Toggle, &options.items);
        assert_eq!(state.count(), 0);
        state.apply(Action::Invert, &options.items);
        assert_eq!(state.selected, [false, true, true, true]);
        assert_eq!(
            MultiSelect::extract(options.items, &state)
                .into_iter()
                .map(|value| value.0)
                .collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    #[test]
    fn sections_respect_leaf_bounds_atomically_and_defaults_cannot_select_headers() {
        use crate::keyboard::Action;
        let mut options = grouped_options();
        options.max = 1;
        let mut state = options.state(true).unwrap();
        state.apply(Action::Toggle, &options.items);
        assert_eq!(state.count(), 0);
        assert!(state.feedback.is_some());
        state.active = Some(1);
        state.apply(Action::Toggle, &options.items);
        state.active = Some(0);
        state.apply(Action::Toggle, &options.items);
        assert_eq!(state.selected, [false, true, false, false]);
        options.defaults = vec![0];
        assert!(options.state(true).is_err());
        let mut options = grouped_options();
        options.min = 4;
        assert!(options.state(true).is_err());
        let mut empty = MultiSelect::<()>::new()
            .choice(MultiSelectItem::section("Empty", []))
            .options;
        let mut state = empty.state(true).unwrap();
        state.apply(Action::Toggle, &empty.items);
        assert_eq!(state.selection(0), SelectionState::Unchecked);
        assert_eq!(state.count(), 0);
        let mut shortcuts = MultiSelect::new()
            .choice(MultiSelectItem::Item(
                SelectItem::new((), "Name").shortcut('n'),
            ))
            .options;
        assert!(shortcuts.state(true).is_err());
    }

    #[test]
    fn structured_rows_keep_annotations_and_values_independent_of_selection_styles() {
        use crate::keyboard::Action;
        let mut options = MultiSelect::new()
            .item((), "Name")
            .render_item(|row| {
                let neutral = console::Style::new().force_styling(true);
                vec![
                    RowSpan::new(
                        row.label,
                        if row.selection == SelectionState::Checked {
                            neutral.clone().green()
                        } else {
                            neutral.clone().white()
                        },
                    ),
                    RowSpan::new(" (managed)", neutral.clone().dim()),
                    RowSpan::new(" = value\x1b[31m\n", neutral),
                ]
            })
            .options;
        let mut state = options.state(true).unwrap();
        let context = RenderContext {
            display_text: options.display_text,
            report: options.report,
            prompt: &options.prompt,
            layout: &options.layout,
            theme: options.theme,
            counter: options.counter,
        };
        let initial = crate::render::frame_configured(&options.items, &state, &context, 24, 90)
            .unwrap()
            .join("\n");
        state.apply(Action::Toggle, &options.items);
        let selected = crate::render::frame_configured(&options.items, &state, &context, 24, 90)
            .unwrap()
            .join("\n");
        let neutral = console::Style::new().force_styling(true);
        assert!(initial.contains(&neutral.clone().white().apply_to("Name").to_string()));
        assert!(selected.contains(&neutral.clone().green().apply_to("Name").to_string()));
        for frame in [&initial, &selected] {
            assert!(frame.contains(&neutral.clone().dim().apply_to(" (managed)").to_string()));
            assert!(frame.contains(" = value "));
            assert!(!frame.contains("\x1b[31m"));
        }
    }

    #[cfg(feature = "fuzzy")]
    #[test]
    fn grouped_fuzzy_search_keeps_members_together_without_losing_section_context() {
        use crate::keyboard::Action;
        let mut options = grouped_options();
        options.search = SearchMode::Fuzzy;
        let mut state = options.state(true).unwrap();
        for character in "eml".chars() {
            state.apply(Action::Text(character), &options.items);
        }
        assert_eq!(state.visible, [0, 1]);
        state.apply(Action::Escape, &options.items);
        for character in "usr".chars() {
            state.apply(Action::Text(character), &options.items);
        }
        assert_eq!(state.visible, [0, 1, 2]);
    }

    #[cfg(feature = "fuzzy")]
    #[test]
    fn grouped_fuzzy_matches_preserve_input_order_across_sections_and_standalone_leaves() {
        use crate::keyboard::Action;
        let mut flat = MultiSelect::new()
            .items([(0, "x---y"), (1, "xy"), (2, "x-y"), (3, "xy")])
            .search(SearchMode::Fuzzy)
            .options;
        let mut ranked = flat.state(true).unwrap();
        for character in "xy".chars() {
            ranked.apply(Action::Text(character), &flat.items);
        }
        // Ensure this query would actually reorder ungrouped choices by match quality.
        assert_ne!(ranked.visible, [0, 1, 2, 3]);
        let mut options = MultiSelect::new()
            .choice(MultiSelectItem::section(
                "First",
                [
                    SelectItem::new(Token(0), "x---y"),
                    SelectItem::new(Token(1), "xy"),
                ],
            ))
            .item(Token(2), "x-y")
            .choice(MultiSelectItem::section(
                "Second",
                [SelectItem::new(Token(3), "xy")],
            ))
            .search(SearchMode::Fuzzy)
            .options;
        let mut state = options.state(true).unwrap();
        for character in "xy".chars() {
            state.apply(Action::Text(character), &options.items);
        }
        assert_eq!(state.visible, [0, 1, 2, 3, 4, 5]);
        state.apply(Action::Invert, &options.items);
        assert_eq!(state.selected, [false, true, true, true, false, true]);
        assert_eq!(state.count(), 4);
        assert_eq!(
            MultiSelect::extract(options.items, &state)
                .into_iter()
                .map(|value| value.0)
                .collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
    }

    #[test]
    fn display_replacements_do_not_change_search_sources_duplicate_identity_or_original_answers() {
        use crate::theme::{DisplayRole, MinimalTheme, ThemeDecorator};
        let base = MinimalTheme::new();
        let seen = std::cell::RefCell::new(Vec::new());
        let theme = ThemeDecorator::new(&base).on_select_item(|base, writer, text, active| {
            // The original query was removed by replacement, so no stale source offsets may color the label.
            assert_eq!(text, "same display");
            base.format_select_prompt_item(writer, text, active)
        });
        let display = |role, text: &str| {
            seen.borrow_mut().push((role, text.to_owned()));
            match role {
                DisplayRole::OptionLabel => "same display".into(),
                DisplayRole::AcceptedAnswer => format!("accepted:{text}"),
                _ => text.to_owned(),
            }
        };
        let mut o = Select::new()
            .with_theme(&theme)
            .with_prompt("Pick")
            .display_text(&display)
            .item(Token(7), "/home/demo/alpha")
            .item(Token(9), "/home/demo/alpha")
            .default(1)
            .search(SearchMode::Typeahead)
            .options;
        let mut state = o.state(false).unwrap();
        let context = RenderContext {
            display_text: o.display_text,
            report: o.report,
            prompt: &o.prompt,
            layout: &o.layout,
            theme: o.theme,
            counter: o.counter,
        };
        let mut keys = [
            Key::Char('h'),
            Key::Char('o'),
            Key::Char('m'),
            Key::Char('e'),
            Key::Enter,
        ]
        .into_iter();
        let result = interaction::drive(
            &o.items,
            &mut state,
            || Ok(keys.next().unwrap()),
            |state| {
                assert_eq!(state.visible, [0, 1]);
                let rows = crate::render::frame_configured(&o.items, state, &context, 24, 90)?;
                assert_eq!(
                    rows.iter()
                        .filter(|row| console::strip_ansi_codes(row).contains("same display"))
                        .count(),
                    2
                );
                Ok(())
            },
        );
        let mut previous = 4;
        let mut summary = String::new();
        assert!(
            interaction::finish(
                &o.items,
                &state,
                &context,
                &mut previous,
                result,
                |_| Ok(()),
                |text| {
                    summary = text.to_owned();
                    Ok(())
                }
            )
            .unwrap()
        );
        let accepted_identity = state.active;
        assert_eq!(accepted_identity, Some(1));
        assert!(console::strip_ansi_codes(&summary).contains("accepted:/home/demo/alpha"));
        assert!(
            seen.borrow()
                .contains(&(DisplayRole::AcceptedAnswer, "/home/demo/alpha".into()))
        );
        state.apply(crate::keyboard::Action::Escape, &o.items);
        for c in "same".chars() {
            state.apply(crate::keyboard::Action::Text(c), &o.items);
        }
        assert!(state.visible.is_empty());
        // Restore only the original identity for consuming extraction, never look up by duplicate display text.
        state.active = accepted_identity;
        assert_eq!(Select::extract(o.items, &state).0, 9);
    }

    #[test]
    fn reporting_policy_does_not_change_owned_values_or_filtered_multi_result_order() {
        for setting in [None, Some(true), Some(false)] {
            let mut single = Select::new()
                .with_prompt("Picked")
                .item(Token(7), "Seven")
                .item(Token(9), "Nine")
                .default(1);
            if let Some(report) = setting {
                single = single.report(report);
            }
            let mut o = single.options;
            assert_eq!(o.report, setting.unwrap_or(true));
            let mut state = o.state(false).unwrap();
            assert!(state.confirmation.is_none());
            let context = RenderContext {
                display_text: o.display_text,
                report: o.report,
                prompt: &o.prompt,
                layout: &o.layout,
                theme: o.theme,
                counter: o.counter,
            };
            let height = std::cell::Cell::new(0);
            let accepted = interaction::drive(
                &o.items,
                &mut state,
                || Ok(Key::Enter),
                |state| {
                    height.set(
                        crate::render::frame_configured(&o.items, state, &context, 24, 90)?.len(),
                    );
                    Ok(())
                },
            );
            let mut previous = height.get();
            let mut summaries = Vec::new();
            assert!(
                interaction::finish(
                    &o.items,
                    &state,
                    &context,
                    &mut previous,
                    accepted,
                    |rows| {
                        assert_eq!(rows, height.get());
                        Ok(())
                    },
                    |text| {
                        summaries.push(text.to_owned());
                        Ok(())
                    }
                )
                .unwrap()
            );
            assert_eq!(previous, 0);
            assert_eq!(summaries.len(), usize::from(o.report));
            assert_eq!(Select::extract(o.items, &state).0, 9);

            let mut multiple = MultiSelect::new()
                .with_prompt("Picked")
                .item_with_description(Token(7), "Same", "First")
                .item_with_description(Token(9), "Beta", "Second")
                .item_with_description(Token(11), "Same", "Third")
                .defaults(&[2, 0])
                .min(1)
                .search(SearchMode::Typeahead);
            if let Some(report) = setting {
                multiple = multiple.report(report);
            }
            let mut o = multiple.options;
            assert_eq!(o.report, setting.unwrap_or(true));
            let mut state = o.state(true).unwrap();
            assert!(state.confirmation.is_none());
            let context = RenderContext {
                display_text: o.display_text,
                report: o.report,
                prompt: &o.prompt,
                layout: &o.layout,
                theme: o.theme,
                counter: o.counter,
            };
            let mut keys = [Key::Char('b'), Key::Char(' '), Key::Escape, Key::Enter].into_iter();
            let accepted = interaction::drive(
                &o.items,
                &mut state,
                || Ok(keys.next().unwrap()),
                |state| {
                    if state.query == "b" {
                        assert!(state.selected[0] && state.selected[2]);
                    }
                    height.set(
                        crate::render::frame_configured(&o.items, state, &context, 24, 90)?.len(),
                    );
                    Ok(())
                },
            );
            let mut previous = height.get();
            summaries.clear();
            assert!(
                interaction::finish(
                    &o.items,
                    &state,
                    &context,
                    &mut previous,
                    accepted,
                    |rows| {
                        assert_eq!(rows, height.get());
                        Ok(())
                    },
                    |text| {
                        summaries.push(text.to_owned());
                        Ok(())
                    }
                )
                .unwrap()
            );
            assert_eq!(previous, 0);
            assert_eq!(summaries.len(), usize::from(o.report));
            assert_eq!(
                MultiSelect::extract(o.items, &state)
                    .into_iter()
                    .map(|value| value.0)
                    .collect::<Vec<_>>(),
                [7, 9, 11]
            );
        }
    }

    #[test]
    fn item_shortcuts_follow_conditionally_omitted_and_reordered_owned_definitions() {
        for writable in [false, true] {
            for reversed in [false, true] {
                for key in ['d', 'D'] {
                    let mut definitions = vec![
                        SelectItem::new(Token(1), "Same")
                            .with_description("Skip")
                            .shortcut('s'),
                    ];
                    if writable {
                        definitions.push(
                            SelectItem::new(Token(2), "Same")
                                .with_description("Absorb")
                                .shortcut('a'),
                        );
                    }
                    definitions.push(
                        SelectItem::new(Token(3), "Same")
                            .with_description("Diff")
                            .shortcut('d'),
                    );
                    if reversed {
                        definitions.reverse();
                    }
                    let mut o = Select::new().choices(definitions).options;
                    let mut state = o.state(false).unwrap();
                    assert_eq!(state.shortcuts.iter().any(|(key, _)| *key == 'a'), writable);
                    assert_eq!(
                        crate::keyboard::decode_for_state(Key::Char('a'), &state),
                        if writable {
                            crate::keyboard::Action::Choose(1)
                        } else {
                            crate::keyboard::Action::Ignore
                        }
                    );
                    let context = RenderContext {
                        display_text: o.display_text,
                        report: o.report,
                        prompt: &o.prompt,
                        layout: &o.layout,
                        theme: o.theme,
                        counter: o.counter,
                    };
                    let mut reads = 0;
                    assert!(
                        interaction::drive(
                            &o.items,
                            &mut state,
                            || {
                                reads += 1;
                                Ok(Key::Char(key))
                            },
                            |state| {
                                let text = crate::render::frame_configured(
                                    &o.items, state, &context, 24, 120,
                                )?
                                .join("\n");
                                assert!(text.contains('D'));
                                Ok(())
                            }
                        )
                        .unwrap()
                    );
                    assert_eq!(reads, 1);
                    assert_eq!(Select::extract(o.items, &state).0, 3);
                }
            }
        }
    }

    #[test]
    fn associated_and_positional_keys_merge_without_silently_replacing_each_other() {
        let mut o = Select::new()
            .item_with_shortcut(Token(1), "One", 'o')
            .item(Token(2), "Two")
            .shortcuts(&[('x', 0)])
            .shortcuts(&[('t', 1), ('y', 0)])
            .options;
        let state = o.state(false).unwrap();
        assert_eq!(state.shortcuts, [('o', 0), ('t', 1), ('y', 0)]);
        assert_eq!(state.active, Some(0));
        let mut default = Select::new()
            .item_with_shortcut(Token(1), "Skip", 's')
            .item_with_shortcut(Token(3), "Diff", 'd')
            .default(1)
            .options;
        let mut state = default.state(false).unwrap();
        assert!(
            interaction::drive(&default.items, &mut state, || Ok(Key::Enter), |_| Ok(())).unwrap()
        );
        assert_eq!(Select::extract(default.items, &state).0, 3);
        let mut cancel = Select::new()
            .item_with_shortcut(Token(1), "Skip", 's')
            .options;
        let mut state = cancel.state(false).unwrap();
        assert!(
            !interaction::drive(&cancel.items, &mut state, || Ok(Key::Escape), |_| Ok(())).unwrap()
        );
    }

    #[test]
    fn paging_and_description_search_keep_hidden_checks_and_original_owned_result_order() {
        let mut o = MultiSelect::new()
            .page_navigation(true)
            .search(SearchMode::Typeahead)
            .search_fields(SearchFields::Description)
            .layout(PromptLayout {
                keybindings_position: crate::ContextPosition::Hidden,
                ..Default::default()
            })
            .options;
        for index in 0..20 {
            o.items.push(Item {
                value: Some(Token(index)),
                label: "Same".into(),
                description: Some(format!("detail-{index:02}")),
                selected: false,
            });
        }
        let mut state = o.state(true).unwrap();
        let context = RenderContext {
            display_text: o.display_text,
            report: o.report,
            prompt: &o.prompt,
            layout: &o.layout,
            theme: o.theme,
            counter: o.counter,
        };
        let mut keys = [
            Key::Char(' '),
            Key::PageDown,
            Key::Char(' '),
            Key::Char('1'),
            Key::Char('9'),
            Key::Char(' '),
            Key::Escape,
            Key::Enter,
        ]
        .into_iter();
        assert!(
            interaction::drive(
                &o.items,
                &mut state,
                || Ok(keys.next().unwrap()),
                |state| {
                    let frame =
                        crate::render::frame_with_navigation(&o.items, state, &context, 7, 90)?;
                    state.navigation = Some(frame.navigation);
                    Ok(())
                }
            )
            .unwrap()
        );
        assert_eq!(
            MultiSelect::extract(o.items, &state)
                .into_iter()
                .map(|value| value.0)
                .collect::<Vec<_>>(),
            [0, 2, 19]
        );
    }

    #[test]
    fn both_widgets_default_to_the_minimal_selection_theme() {
        let single = Select::<()>::new();
        let multiple = MultiSelect::<()>::new();
        for theme in [single.options.theme, multiple.options.theme] {
            let mut prompt = String::new();
            theme.format_prompt(&mut prompt, "Services").unwrap();
            assert_eq!(console::strip_ansi_codes(&prompt), "Services ›");
            let mut item = String::new();
            theme
                .format_multi_select_prompt_item(&mut item, "API", true, false)
                .unwrap();
            assert_eq!(console::strip_ansi_codes(&item), "  ✔ API");
        }
    }

    #[test]
    fn inline_boolean_choices_accept_arrows_enter_and_case_insensitive_shortcuts() {
        for (keys, expected) in [
            (vec![Key::Enter], false),
            (vec![Key::ArrowLeft, Key::Enter], true),
            (vec![Key::ArrowRight, Key::Enter], true),
            (vec![Key::Char('y')], true),
            (vec![Key::Char('Y')], true),
            (vec![Key::Char('n')], false),
            (vec![Key::Char('N')], false),
        ] {
            let o = Select::new()
                .items([(true, "Yes"), (false, "No")])
                .default(1)
                .inline()
                .shortcuts(&[('y', 0), ('n', 1)])
                .options;
            let mut state = State::new(&o.items, o.search, false, 0, 2, o.default);
            state.inline = o.inline;
            state.shortcuts = o.shortcuts;
            let mut keys = keys.into_iter();
            assert!(
                interaction::drive(
                    &o.items,
                    &mut state,
                    || Ok(keys.next().unwrap()),
                    |_| Ok(())
                )
                .unwrap()
            );
            assert_eq!(Select::extract(o.items, &state), expected);
        }
    }

    #[test]
    fn successful_single_interaction_returns_the_original_non_clone_value() {
        let widget = Select::new()
            .item(Token(7), "Seven")
            .item_with_description(Token(9), "Nine", "Independent")
            .default(1);
        let o = widget.options;
        assert_eq!(o.items[1].description.as_deref(), Some("Independent"));
        let mut state = State::new(&o.items, o.search, false, 0, 2, o.default);
        assert!(interaction::drive(&o.items, &mut state, || Ok(Key::Enter), |_| Ok(())).unwrap());
        assert_eq!(Select::extract(o.items, &state).0, 9);
    }

    #[test]
    fn duplicate_labels_with_inline_descriptions_return_the_original_default_value() {
        let o = Select::new()
            .item_with_description(Token(7), "Same", "First detail")
            .item_with_description(Token(9), "Same", "Second detail")
            .default(1)
            .layout(PromptLayout {
                description_position: crate::DescriptionPosition::Inline,
                ..Default::default()
            })
            .options;
        let mut state = State::new(&o.items, o.search, false, 0, 2, o.default);
        let context = RenderContext {
            display_text: o.display_text,
            report: o.report,
            prompt: &o.prompt,
            layout: &o.layout,
            theme: o.theme,
            counter: o.counter,
        };
        assert!(
            interaction::drive(
                &o.items,
                &mut state,
                || Ok(Key::Enter),
                |state| {
                    let rows = crate::render::frame_configured(&o.items, state, &context, 24, 120)?;
                    assert!(rows.iter().any(|row| {
                        console::strip_ansi_codes(row).contains("> Same - Second detail")
                    }));
                    Ok(())
                }
            )
            .unwrap()
        );
        let summary = crate::render::summary(&o.items, &state, "Picked", o.theme).unwrap();
        assert_eq!(console::strip_ansi_codes(&summary), "Picked · Same");
        assert_eq!(Select::extract(o.items, &state).0, 9);
    }

    #[test]
    fn described_multi_results_keep_hidden_checks_and_return_non_clone_values_in_original_order() {
        let mut o = MultiSelect::new()
            .item_with_description(Token(7), "Same", "First detail")
            .item_with_description(Token(9), "Beta", "Second detail")
            .item_with_description(Token(11), "Same", "Third detail")
            .defaults(&[2, 0])
            .search(SearchMode::Typeahead)
            .layout(PromptLayout {
                description_position: crate::DescriptionPosition::Inline,
                ..Default::default()
            })
            .options;
        for &index in &o.defaults {
            o.items[index].selected = true;
        }
        let mut state = State::new(&o.items, o.search, true, 0, 3, 0);
        let mut keys = [
            Key::Char('b'),
            Key::Char('e'),
            Key::Char('t'),
            Key::Char('a'),
            Key::Char(' '),
            Key::Escape,
            Key::Enter,
        ]
        .into_iter();
        assert!(
            interaction::drive(
                &o.items,
                &mut state,
                || Ok(keys.next().unwrap()),
                |state| {
                    if state.query == "beta" {
                        assert_eq!(state.visible, [1]);
                        assert!(state.selected[0] && state.selected[2]);
                        let context = RenderContext {
                            display_text: o.display_text,
                            report: o.report,
                            prompt: &o.prompt,
                            layout: &o.layout,
                            theme: o.theme,
                            counter: o.counter,
                        };
                        let rows =
                            crate::render::frame_configured(&o.items, state, &context, 24, 120)?;
                        assert!(rows.iter().any(|row| {
                            console::strip_ansi_codes(row).contains("Beta - Second detail")
                        }));
                    }
                    Ok(())
                }
            )
            .unwrap()
        );
        let summary = crate::render::summary(&o.items, &state, "Picked", o.theme).unwrap();
        assert_eq!(
            console::strip_ansi_codes(&summary),
            "Picked · Same, Beta, Same"
        );
        state.visible.reverse();
        assert_eq!(
            MultiSelect::extract(o.items, &state)
                .into_iter()
                .map(|value| value.0)
                .collect::<Vec<_>>(),
            [7, 9, 11]
        );
    }

    #[cfg(feature = "fuzzy")]
    #[test]
    fn fuzzy_single_selection_matches_noncontiguous_text_and_returns_its_owned_value() {
        let widget = Select::new()
            .items([(Token(7), "cargo build"), (Token(9), "cargo test")])
            .search(SearchMode::Fuzzy);
        let o = widget.options;
        let mut state = State::new(&o.items, o.search, false, 0, 2, 0);
        let mut keys = [Key::Char('c'), Key::Char('t'), Key::Enter].into_iter();
        assert!(
            interaction::drive(
                &o.items,
                &mut state,
                || Ok(keys.next().unwrap()),
                |_| Ok(())
            )
            .unwrap()
        );
        assert_eq!(Select::extract(o.items, &state).0, 9);
    }

    #[test]
    fn multi_results_move_owned_values_in_original_order_after_reordering() {
        let widget = MultiSelect::new()
            .items([
                (Token(7), "Seven"),
                (Token(9), "Nine"),
                (Token(11), "Eleven"),
            ])
            .defaults(&[2, 0, 2]);
        let mut o = widget.options;
        for &i in &o.defaults {
            o.items[i].selected = true;
        }
        let mut state = State::new(&o.items, o.search, true, 0, 3, 0);
        state.visible.reverse();
        assert!(interaction::drive(&o.items, &mut state, || Ok(Key::Enter), |_| Ok(())).unwrap());
        assert_eq!(
            MultiSelect::extract(o.items, &state)
                .into_iter()
                .map(|v| v.0)
                .collect::<Vec<_>>(),
            [7, 11]
        );
    }
}

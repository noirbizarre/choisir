use crate::{
    CounterPosition, Error, PromptLayout, Result, SearchMode, interaction,
    layout::PromptMetadata,
    render::RenderContext,
    state::{Item, State, validate, validate_shortcuts},
    theme::DEFAULT_THEME,
};
use console::Term;
use dialoguer::theme::Theme;

struct Options<'a, T> {
    items: Vec<Item<T>>,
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
}

impl<T> Default for Options<'_, T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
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
        }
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
                    value,
                    label: label.into(),
                    description: None,
                    selected: false,
                });
                self
            }
            /// Add an option with contextual description (not searched).
            /// Placement, style and separator are controlled by [`PromptLayout`].
            /// Descriptions are omitted from accepted summaries.
            pub fn item_with_description(
                mut self,
                value: T,
                label: impl Into<String>,
                description: impl Into<String>,
            ) -> Self {
                self.options.items.push(Item {
                    value,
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
            /// Interact on stderr. Cancellation returns Error::Cancelled.
            ///
            /// # Errors
            /// Returns a configuration, terminal, formatting, or cancellation error.
            pub fn interact(self) -> Result<$output> {
                self.interact_on(&Term::buffered_stderr())
            }
            /// Interact on stderr; cancellation returns None.
            ///
            /// # Errors
            /// Returns configuration, terminal or theme errors.
            pub fn interact_opt(self) -> Result<Option<$output>> {
                self.interact_on_opt(&Term::buffered_stderr())
            }
            /// Interact on a console terminal. Cancellation returns Error::Cancelled.
            ///
            /// # Errors
            /// Returns a configuration, terminal, formatting, or cancellation error.
            pub fn interact_on(self, term: &Term) -> Result<$output> {
                self.interact_on_opt(term)?.ok_or(Error::Cancelled)
            }
            /// Interact on a console terminal; cancellation returns None.
            ///
            /// # Errors
            /// Rejects empty lists, invalid defaults/bounds, nonterminals and I/O/theme failures.
            pub fn interact_on_opt(mut self, term: &Term) -> Result<Option<$output>> {
                for &i in &self.options.defaults {
                    if let Some(item) = self.options.items.get_mut(i) {
                        item.selected = true;
                    }
                }
                let o = self.options;
                validate(&o.items, o.default, &o.defaults, o.min, o.max)?;
                validate_shortcuts(o.items.len(), o.search, &o.shortcuts)?;
                let mut state = State::new(
                    &o.items,
                    o.search,
                    $multiple,
                    o.min,
                    o.max.min(o.items.len()),
                    o.default,
                );
                state.inline = o.inline;
                state.shortcuts = o.shortcuts;
                let context = RenderContext {
                    prompt: &o.prompt,
                    layout: &o.layout,
                    theme: o.theme,
                    counter: o.counter,
                };
                if !interaction::run(term, &o.items, &mut state, &context)? {
                    return Ok(None);
                }
                Ok(Some(Self::extract(o.items, &state)))
            }
        }
    };
}
shared!(Select, T, false);
shared!(MultiSelect, Vec<T>, true);

impl<T> Select<'_, T> {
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
    fn extract(items: Vec<Item<T>>, state: &State) -> T {
        items
            .into_iter()
            .nth(
                state
                    .active
                    .expect("accepted single selection has an active item"),
            )
            .unwrap()
            .value
    }
}
impl<T> MultiSelect<'_, T> {
    /// Choose a counter beside the question, before footer keybindings, or hidden (default).
    /// Constraint errors remain visible regardless of placement.
    pub fn counter(mut self, position: CounterPosition) -> Self {
        self.options.counter = position;
        self
    }
    /// Preselect original indices. Repeated indices are idempotent.
    ///
    /// Invalid indices or a count above the maximum fail before terminal interaction.
    /// A count below the minimum is allowed so the user can add selections.
    pub fn defaults(mut self, indices: &[usize]) -> Self {
        self.options.defaults = indices.to_vec();
        self
    }
    /// Require at least this many selections before confirmation (default: zero).
    /// Impossible bounds produce a configuration error on interaction.
    pub fn min(mut self, count: usize) -> Self {
        self.options.min = count;
        self
    }
    /// Limit selections (default: all options). Global inversion may exceed this until corrected.
    /// A maximum larger than the option list is allowed and effectively capped at its length.
    pub fn max(mut self, count: usize) -> Self {
        self.options.max = count;
        self
    }
    fn extract(items: Vec<Item<T>>, state: &State) -> Vec<T> {
        items
            .into_iter()
            .zip(&state.selected)
            .filter_map(|(i, selected)| selected.then_some(i.value))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use console::Key;

    struct Token(u32);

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

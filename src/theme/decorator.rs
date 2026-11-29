use dialoguer::theme::Theme;
use std::fmt;

// One inventory keeps defaults, exact delegation and overrides in sync, including optional upstream hooks.
macro_rules! decorator {
    ($( $(#[$attr:meta])* $builder:ident => $hook:ident : $callback:ident ( $( $arg:ident : $ty:ty ),* ); )*) => {
        $( $(#[$attr])* type $callback<'a> = dyn Fn(&dyn Theme, &mut dyn fmt::Write, $($ty),*) -> fmt::Result + 'a; )*

        /// An exact forwarding Dialoguer theme with independently replaceable hook overrides.
        ///
        /// Unmodified hooks call the same hook on the borrowed base, preserving its custom
        /// behavior rather than inheriting Dialoguer defaults. `on_prompt` changes only
        /// `format_prompt`, not separately forwarded widget-specific prompt hooks.
        ///
        /// Overrides are trusted formatters receiving the original writer and arguments,
        /// which may already contain highlights, styled context and layout-owned boundaries.
        /// Preserve those arguments when delegating. Use widget `display_text` builders for
        /// safe logical plain-text changes before composition instead.
        ///
        /// Optional upstream hooks require `dialoguer-password` or `dialoguer-fuzzy-select`.
        /// Enabling a Dialoguer feature elsewhere does not enable this crate's forwarding
        /// for that family; without its compatibility feature, it is outside this guarantee.
        ///
        /// ```
        /// use choisir::theme::{MinimalTheme, ThemeDecorator};
        /// let base = MinimalTheme::new();
        /// let theme = ThemeDecorator::new(&base).on_select_item(|base, writer, text, active| {
        ///     base.format_select_prompt_item(writer, text, active)
        /// });
        /// ```
        pub struct ThemeDecorator<'a> {
            base: &'a dyn Theme,
            $( $(#[$attr])* $builder: Option<Box<$callback<'a>>>, )*
        }

        impl<'a> ThemeDecorator<'a> {
            /// Borrow any Dialoguer theme, forwarding every supported hook unchanged.
            pub fn new(base: &'a dyn Theme) -> Self {
                Self { base, $( $(#[$attr])* $builder: None, )* }
            }

            $(
                $(#[$attr])*
                #[doc = concat!("Override only `", stringify!($hook), "`; replaces an earlier override of that hook.")]
                #[doc = "The callback receives the immediate base, original writer and unchanged hook arguments."]
                pub fn $builder<F>(mut self, callback: F) -> Self
                where F: Fn(&dyn Theme, &mut dyn fmt::Write, $($ty),*) -> fmt::Result + 'a {
                    self.$builder = Some(Box::new(callback));
                    self
                }
            )*
        }

        impl Theme for ThemeDecorator<'_> {
            $(
                $(#[$attr])*
                fn $hook(&self, writer: &mut dyn fmt::Write, $($arg: $ty),*) -> fmt::Result {
                    match &self.$builder {
                        Some(callback) => callback(self.base, writer, $($arg),*),
                        None => self.base.$hook(writer, $($arg),*),
                    }
                }
            )*
        }
    };
}

decorator! {
    on_prompt => format_prompt: Prompt (prompt: &str);
    on_error => format_error: Error (error: &str);
    on_select_prompt => format_select_prompt: SelectPrompt (prompt: &str);
    on_select_item => format_select_prompt_item: SelectItem (text: &str, active: bool);
    on_select_selection => format_select_prompt_selection: SelectSelection (prompt: &str, selection: &str);
    on_multi_select_prompt => format_multi_select_prompt: MultiPrompt (prompt: &str);
    on_multi_select_item => format_multi_select_prompt_item: MultiItem (text: &str, checked: bool, active: bool);
    on_multi_select_selection => format_multi_select_prompt_selection: MultiSelection (prompt: &str, selections: &[&str]);
    on_input_prompt => format_input_prompt: InputPrompt (prompt: &str, default: Option<&str>);
    on_input_selection => format_input_prompt_selection: InputSelection (prompt: &str, selection: &str);
    on_confirm_prompt => format_confirm_prompt: ConfirmPrompt (prompt: &str, default: Option<bool>);
    on_confirm_selection => format_confirm_prompt_selection: ConfirmSelection (prompt: &str, selection: Option<bool>);
    on_sort_prompt => format_sort_prompt: SortPrompt (prompt: &str);
    on_sort_item => format_sort_prompt_item: SortItem (text: &str, picked: bool, active: bool);
    on_sort_selection => format_sort_prompt_selection: SortSelection (prompt: &str, selections: &[&str]);
    #[cfg(feature = "dialoguer-password")]
    on_password_prompt => format_password_prompt: PasswordPrompt (prompt: &str);
    #[cfg(feature = "dialoguer-password")]
    on_password_selection => format_password_prompt_selection: PasswordSelection (prompt: &str);
    #[cfg(feature = "dialoguer-fuzzy-select")]
    on_fuzzy_select_prompt => format_fuzzy_select_prompt: FuzzyPrompt (prompt: &str, search_term: &str, bytes_pos: usize);
    #[cfg(feature = "dialoguer-fuzzy-select")]
    on_fuzzy_select_item => format_fuzzy_select_prompt_item: FuzzyItem (text: &str, active: bool, highlight_matches: bool, matcher: &fuzzy_matcher::skim::SkimMatcherV2, search_term: &str);
}

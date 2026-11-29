use crate::layout::clean;

/// Logical plain-text content transformed before choisir adds styling and layout structure.
///
/// This does not transform values, search sources, editable text, help/descriptions,
/// counters or errors. Confirm's boolean wording belongs to its Theme hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DisplayRole {
    /// The question alone, both while interacting and in accepted summaries.
    Question,
    /// An interactive Select/MultiSelect label, before search highlighting.
    OptionLabel,
    /// An Input default's ghost preview or theme Hint argument, never its actual value.
    DefaultPreview,
    /// Each selected original label or Input reporting text, independently of its preview/label transform.
    AcceptedAnswer,
}

pub(crate) type DisplayText<'a> = Option<&'a (dyn Fn(DisplayRole, &str) -> String + 'a)>;

pub(crate) fn text(transform: DisplayText<'_>, role: DisplayRole, original: &str) -> String {
    let plain = clean(original);
    match transform {
        // Sanitize replacements before the renderer introduces its own newlines, markers or ANSI.
        Some(transform) => clean(&transform(role, &plain)),
        None => plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_callbacks_receive_plain_content_and_cannot_inject_terminal_structure() {
        let transform = |role, original: &str| {
            assert_eq!(role, DisplayRole::Question);
            assert_eq!(original, " Q ");
            "\x1b[32mreplaced\x1b[0m\n\u{1e}\t".to_owned()
        };
        assert_eq!(
            text(
                Some(&transform),
                DisplayRole::Question,
                "\x1b[31m Q\t\x1b[0m"
            ),
            "replaced   "
        );
        assert_eq!(text(None, DisplayRole::OptionLabel, " a  b "), " a  b ");
    }
}

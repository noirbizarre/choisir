use std::{iter::Peekable, ops::Range, vec::IntoIter};
use unicode_segmentation::UnicodeSegmentation;

type Events<'a> = Peekable<IntoIter<(usize, &'a str)>>;

fn split_ansi(text: &str) -> (String, Events<'_>) {
    let mut plain = String::new();
    let mut events = Vec::new();
    for (part, ansi) in console::AnsiCodeIterator::new(text) {
        if ansi {
            events.push((plain.len(), part));
        } else {
            plain.push_str(part);
        }
    }
    (plain, events.into_iter().peekable())
}

fn code(text: &str, line: &mut String, styles: &mut String) {
    line.push_str(text);
    if text == "\x1b[0m" || text == "\x1b[m" {
        styles.clear();
    } else if text.ends_with('m') {
        styles.push_str(text);
    }
}

fn emit(
    plain: &str,
    range: Range<usize>,
    events: &mut Events<'_>,
    line: &mut String,
    styles: &mut String,
    visible: bool,
) {
    let mut cursor = range.start;
    while events.peek().is_some_and(|(offset, _)| *offset < range.end) {
        let (offset, text) = events.next().unwrap();
        if visible {
            line.push_str(&plain[cursor..offset]);
        }
        code(text, line, styles);
        cursor = offset;
    }
    if visible {
        line.push_str(&plain[cursor..range.end]);
    }
}

fn flush(line: &mut String, styles: &str, result: &mut Vec<String>, columns: &mut usize) {
    // Independent rows can be clipped or cleared without leaving a button background active.
    if !styles.is_empty() {
        line.push_str("\x1b[0m");
    }
    result.push(std::mem::replace(line, styles.to_owned()));
    *columns = 0;
}

pub(crate) fn truncate(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let (plain, mut events) = split_ansi(text);
    let (mut line, mut styles) = (String::new(), String::new());
    let (mut columns, mut clipped) = (0, false);
    for (offset, grapheme) in plain.grapheme_indices(true) {
        let size = console::measure_text_width(grapheme);
        if columns + size > width {
            clipped = true;
        }
        emit(
            &plain,
            offset..offset + grapheme.len(),
            &mut events,
            &mut line,
            &mut styles,
            !clipped,
        );
        if !clipped {
            columns += size;
        }
    }
    for (_, text) in events {
        code(text, &mut line, &mut styles);
    }
    if !styles.is_empty() {
        line.push_str("\x1b[0m");
    }
    line
}

pub(crate) fn lines(text: &str, width: usize) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    // Even non-wrapping rows must replay styles across theme-generated newlines.
    let mut rows = wrapped_lines(text, usize::MAX);
    if text.ends_with('\n') {
        rows.pop();
    }
    rows.into_iter().map(|row| truncate(&row, width)).collect()
}

pub(crate) fn ellipsize(text: &str, width: usize) -> String {
    if console::measure_text_width(text) <= width {
        return text.into();
    }
    let ellipsis = "…";
    let size = console::measure_text_width(ellipsis);
    if width < size {
        return String::new();
    }
    format!("{}{ellipsis}", truncate(text, width - size))
}

// Keep Unicode's existing word boundaries, only gluing pieces explicitly connected by NBSP.
fn wrapping_runs(plain: &str) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    let breakable = |c: char| (c.is_whitespace() && c != '\u{a0}') || c.is_control();
    for (start, word) in plain.split_word_bound_indices() {
        let mut pieces = word.char_indices().peekable();
        while let Some((local, first)) = pieces.next() {
            let nbsp = first == '\u{a0}';
            while pieces.peek().is_some_and(|(_, c)| (*c == '\u{a0}') == nbsp) {
                pieces.next();
            }
            let end = start + pieces.peek().map_or(word.len(), |(offset, _)| *offset);
            let range = start + local..end;
            let text = &plain[range.clone()];
            let join = runs.last().is_some_and(|previous| {
                let previous = &plain[previous.clone()];
                (nbsp || previous.ends_with('\u{a0}'))
                    && !previous.chars().any(breakable)
                    && !text.chars().any(breakable)
            });
            if join {
                runs.last_mut().unwrap().end = end;
            } else {
                runs.push(range);
            }
        }
    }
    runs
}

pub(crate) fn wrapped_lines(text: &str, width: usize) -> Vec<String> {
    wrap(text, width, false).0
}

/// Split only at the layout-owned boundary, preserving ANSI state across arbitrary themed rows.
pub(crate) fn confirmation_lines(
    text: &str,
    width: usize,
) -> crate::Result<(Vec<String>, Vec<String>)> {
    let plain = console::strip_ansi_codes(text);
    let boundary = super::CONFIRM_BOUNDARY;
    if plain.matches(boundary).count() != 1
        || !plain.split_once(boundary).unwrap().0.ends_with('\n')
    {
        return Err(crate::Error::Configuration(
            "Confirm Below requires the theme to preserve the supplied layout newline and boundary exactly once; preserve the prompt argument verbatim or use ConfirmPosition::Inline".into(),
        ));
    }
    let (mut rows, split) = wrap(text, width, true);
    let controls = rows.split_off(split.unwrap());
    Ok((rows, controls))
}

fn wrap(text: &str, width: usize, partition: bool) -> (Vec<String>, Option<usize>) {
    if width == 0 {
        return (vec![String::new()], partition.then_some(0));
    }
    let (plain, mut events) = split_ansi(text);
    let (mut line, mut styles, mut result) = (String::new(), String::new(), Vec::new());
    let mut columns = 0;
    let mut split = None;
    // Segment plain text before replaying ANSI: a style change inside a word or
    // emoji must not become a word/grapheme boundary (notably colored Y + "es").
    let runs = wrapping_runs(&plain);
    let mut words = Vec::new();
    for range in runs {
        let word = &plain[range.clone()];
        if word.contains('\u{a0}') && console::measure_text_width(word) > width {
            // An impossible-to-fit group must yield to ordinary words before splitting graphemes.
            words.extend(
                word.split_word_bound_indices()
                    .map(|(offset, part)| (range.start + offset, part)),
            );
        } else {
            words.push((range.start, word));
        }
    }
    for (start, word) in words {
        let size = console::measure_text_width(word);
        if !word.contains('\n') && columns > 0 && size <= width && columns + size > width {
            if console::strip_ansi_codes(&line).trim().is_empty() {
                line = styles.clone();
                columns = 0;
            } else {
                flush(&mut line, &styles, &mut result, &mut columns);
            }
        }
        for (local, grapheme) in word.grapheme_indices(true) {
            if partition && grapheme == "\u{1e}" {
                emit(
                    &plain,
                    start + local..start + local + grapheme.len(),
                    &mut events,
                    &mut line,
                    &mut styles,
                    false,
                );
                split = Some(result.len());
                continue;
            }
            let size = console::measure_text_width(grapheme);
            let newline = grapheme.contains('\n');
            if newline || (size <= width && columns + size > width) {
                flush(&mut line, &styles, &mut result, &mut columns);
            }
            let visible = !newline && size <= width;
            emit(
                &plain,
                start + local..start + local + grapheme.len(),
                &mut events,
                &mut line,
                &mut styles,
                visible,
            );
            if visible {
                columns += size;
            }
        }
    }
    for (_, text) in events {
        code(text, &mut line, &mut styles);
    }
    if !styles.is_empty() {
        line.push_str("\x1b[0m");
    }
    result.push(line);
    (result, split)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visible(rows: Vec<String>) -> Vec<String> {
        rows.iter()
            .map(|row| console::strip_ansi_codes(row).replace('\u{a0}', " "))
            .collect()
    }

    #[test]
    fn nonbreaking_runs_move_intact_only_when_the_remaining_columns_are_too_narrow() {
        let text = "Q › \u{a0}Yes\u{a0}\u{a0}No\u{a0}";
        assert_eq!(visible(wrapped_lines(text, 13)), ["Q ›  Yes  No "]);
        assert_eq!(visible(wrapped_lines(text, 12)), ["Q › ", " Yes  No "]);
        assert_eq!(visible(wrapped_lines(text, 9)), ["Q › ", " Yes  No "]);
        assert_eq!(
            visible(wrapped_lines("left \u{a0}a\u{a0}b\u{a0} right", 7)),
            ["left ", " a b  ", "right"]
        );
    }

    #[test]
    fn nonbreaking_runs_preserve_unicode_ansi_and_explicit_newlines() {
        let text = "Q \x1b[44m\u{a0}Y\x1b[32mes\x1b[0m\x1b[44m\u{a0}No\u{a0}\x1b[0m";
        let rows = wrapped_lines(text, 9);
        assert_eq!(visible(rows.clone()), ["Q ", " Yes No "]);
        assert!(rows[1].contains("\x1b[32m"));
        assert!(rows[1].ends_with("\x1b[0m"));
        assert_eq!(
            visible(wrapped_lines("a\u{a0}b\r\nc\u{a0}d", 8)),
            ["a b", "c d"]
        );
        let text = "\u{a0}Yes\u{a0}No\u{a0}界e\u{301}👩‍👩‍👧‍👦";
        for width in 0..20 {
            let rows = wrapped_lines(text, width);
            assert!(
                rows.iter()
                    .all(|row| console::measure_text_width(row) <= width)
            );
            if width >= 3 {
                assert!(rows.iter().any(|row| row.contains("Yes")));
            }
            if width >= 2 {
                assert!(rows.iter().any(|row| row.contains("e\u{301}")));
            }
        }
    }

    #[test]
    fn confirmation_boundaries_preserve_styles_but_never_reach_the_output() {
        let text = "\x1b[1mfirst\nsecond\n\u{1e}\x1b[0mcontrols\nmore controls";
        let (heading, controls) = confirmation_lines(text, usize::MAX).unwrap();
        assert_eq!(visible(heading.clone()), ["first", "second"]);
        assert_eq!(visible(controls.clone()), ["controls", "more controls"]);
        assert!(heading.iter().all(|row| row.ends_with("\x1b[0m")));
        assert!(
            !heading
                .iter()
                .chain(&controls)
                .any(|row| row.contains('\u{1e}'))
        );
        for invalid in ["missing", "no newline\u{1e}controls", "a\n\u{1e}b\n\u{1e}c"] {
            let error = confirmation_lines(invalid, 20).unwrap_err();
            assert!(matches!(error, crate::Error::Configuration(_)));
            assert!(error.to_string().contains("ConfirmPosition::Inline"));
        }
    }
}

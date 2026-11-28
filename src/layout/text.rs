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

pub(crate) fn wrapped_lines(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![String::new()];
    }
    let (plain, mut events) = split_ansi(text);
    let (mut line, mut styles, mut result) = (String::new(), String::new(), Vec::new());
    let mut columns = 0;
    // Segment plain text before replaying ANSI: a style change inside a word or
    // emoji must not become a word/grapheme boundary (notably colored Y + "es").
    for (start, word) in plain.split_word_bound_indices() {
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
    result
}

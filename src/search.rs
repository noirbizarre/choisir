use crate::SearchMode;

// Build one matcher per frame, then reuse it for searchable fields in the bounded viewport.
pub(crate) struct Matches {
    mode: SearchMode,
    query: String,
    #[cfg(feature = "fuzzy")]
    fuzzy: Option<frizbee::Matcher>,
}

pub(crate) fn highlight(label: &str, indices: &[usize], style: &console::Style) -> String {
    let mut output = String::new();
    let mut start = 0;
    let mut matched = false;
    for (index, character) in label.char_indices() {
        // Frizbee may identify UTF-8 continuation bytes: highlight their entire character.
        let next = indices
            .iter()
            .any(|&i| (index..index + character.len_utf8()).contains(&i));
        if next != matched {
            let part = &label[start..index];
            if matched {
                output.push_str(&style.apply_to(part).to_string());
            } else {
                output.push_str(part);
            }
            start = index;
            matched = next;
        }
    }
    if matched {
        output.push_str(&style.apply_to(&label[start..]).to_string());
    } else {
        output.push_str(&label[start..]);
    }
    output
}

impl Matches {
    pub fn new(mode: SearchMode, query: &str) -> Self {
        Self {
            mode,
            query: query.to_lowercase(),
            #[cfg(feature = "fuzzy")]
            fuzzy: (mode == SearchMode::Fuzzy && !query.is_empty())
                .then(|| frizbee::Matcher::new(query, &frizbee::Config::default())),
        }
    }

    pub fn indices(&mut self, label: &str) -> Vec<usize> {
        if self.query.is_empty() {
            return Vec::new();
        }
        match self.mode {
            SearchMode::Disabled => Vec::new(),
            SearchMode::Typeahead => {
                let folded = label.to_lowercase();
                let ranges: Vec<_> = folded
                    .match_indices(&self.query)
                    .map(|(start, text)| start..start + text.len())
                    .collect();
                let mut offset = 0;
                label
                    .char_indices()
                    .filter_map(|(index, c)| {
                        // Lowercasing may expand a character; map folded byte spans back to the original label.
                        let end = offset + c.to_lowercase().map(char::len_utf8).sum::<usize>();
                        let matched = ranges
                            .iter()
                            .any(|range| range.start < end && range.end > offset);
                        offset = end;
                        matched.then_some(index)
                    })
                    .collect()
            }
            #[cfg(feature = "fuzzy")]
            SearchMode::Fuzzy => self
                .fuzzy
                .as_mut()
                .and_then(|matcher| matcher.match_one_indices(label, 0))
                .map(|m| m.indices.into_iter().map(|i| i as usize).collect())
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substring_highlights_follow_original_utf8_positions_and_case_expansions() {
        assert_eq!(
            Matches::new(SearchMode::Typeahead, "é").indices("CAFÉ café"),
            [3, 9]
        );
        assert_eq!(
            Matches::new(SearchMode::Typeahead, "i").indices("İris"),
            [0, 3]
        );
        assert!(
            Matches::new(SearchMode::Typeahead, "")
                .indices("Alpha")
                .is_empty()
        );
        assert!(
            Matches::new(SearchMode::Disabled, "a")
                .indices("Alpha")
                .is_empty()
        );
    }

    #[cfg(feature = "fuzzy")]
    #[test]
    fn fuzzy_highlights_use_frizbee_alignment_for_noncontiguous_matches() {
        let mut indices = Matches::new(SearchMode::Fuzzy, "ct").indices("cargo test");
        indices.sort_unstable();
        assert_eq!(indices, [0, 6]);
        assert!(
            Matches::new(SearchMode::Fuzzy, "zzz")
                .indices("cargo test")
                .is_empty()
        );
    }
}

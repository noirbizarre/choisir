use crate::{Error, Result, keyboard::Action};

pub(crate) type RowRenderer =
    std::sync::Arc<dyn Fn(crate::MultiSelectRow<'_>) -> Vec<crate::RowSpan> + Send + Sync>;

/// How configured option fields are searched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchMode {
    /// Printable text is ignored unless bound to enabled navigation or a choice shortcut.
    #[default]
    Disabled,
    /// Case-insensitive substring matching in input order.
    Typeahead,
    /// Frizbee score order, with input order breaking ties. Requires `fuzzy`.
    #[cfg(feature = "fuzzy")]
    Fuzzy,
}

/// Option fields searched by the independently configured [`SearchMode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchFields {
    /// Search labels only, retaining the existing label-matching behavior (default).
    #[default]
    Label,
    /// Search normalized descriptions only; labels are not highlighted.
    Description,
    /// Match the whole query independently against either sanitized field.
    /// Fuzzy ranking uses the best field score, with original input order breaking ties.
    LabelAndDescription,
}

impl SearchFields {
    pub(crate) fn label(self) -> bool {
        self != Self::Description
    }
    pub(crate) fn description(self) -> bool {
        self != Self::Label
    }
}

// Identity is the immutable vector position; filtering only rearranges indices.
pub(crate) struct Item<T> {
    pub value: T,
    pub label: String,
    pub description: Option<String>,
    pub selected: bool,
}

// Targets describe the last successfully drawn viewport, never terminal geometry inside selection logic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NavigationGeometry {
    pub effective_inline: bool,
    pub page_up: Option<usize>,
    pub page_down: Option<usize>,
}

pub(crate) struct State {
    pub visible: Vec<usize>,
    pub active: Option<usize>,
    pub selected: Vec<bool>,
    pub query: String,
    pub search: SearchMode,
    pub multiple: bool,
    pub min: usize,
    pub max: usize,
    pub feedback: Option<String>,
    pub inline: bool,
    pub shortcuts: Vec<(char, usize)>,
    pub confirmation: Option<Confirmation>,
    pub vim_navigation: bool,
    pub page_navigation: bool,
    pub search_fields: SearchFields,
    pub navigation: Option<NavigationGeometry>,
    // Ranges include the header, whose selection bit stays false to avoid counting it as a value.
    pub groups: Vec<std::ops::Range<usize>>,
    pub row_renderer: Option<RowRenderer>,
    #[cfg(feature = "fuzzy")]
    matcher: frizbee::Matcher,
}

pub(crate) struct Confirmation {
    pub allow_cancel: bool,
    pub wait_for_newline: bool,
    pub show_default: bool,
    pub interacted: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Continue,
    Accept,
    Cancel,
}

impl State {
    pub fn new<T>(
        items: &[Item<T>],
        search: SearchMode,
        multiple: bool,
        min: usize,
        max: usize,
        default: usize,
    ) -> Self {
        Self {
            visible: (0..items.len()).collect(),
            active: Some(default),
            selected: items.iter().map(|i| i.selected).collect(),
            query: String::new(),
            search,
            multiple,
            min,
            max,
            feedback: None,
            inline: false,
            shortcuts: Vec::new(),
            confirmation: None,
            vim_navigation: false,
            page_navigation: false,
            search_fields: SearchFields::Label,
            navigation: None,
            groups: Vec::new(),
            row_renderer: None,
            #[cfg(feature = "fuzzy")]
            matcher: frizbee::Matcher::new("", &frizbee::Config::default()),
        }
    }

    pub fn count(&self) -> usize {
        self.selected.iter().filter(|v| **v).count()
    }

    pub fn is_section(&self, index: usize) -> bool {
        self.groups.iter().any(|group| group.start == index)
    }

    pub fn selection(&self, index: usize) -> crate::SelectionState {
        use crate::SelectionState::{Checked, Mixed, Unchecked};
        if let Some(group) = self.groups.iter().find(|group| group.start == index) {
            let children = &self.selected[group.start + 1..group.end];
            let count = children.iter().filter(|selected| **selected).count();
            if count == 0 {
                Unchecked
            } else if count == children.len() {
                Checked
            } else {
                Mixed
            }
        } else if self.selected[index] {
            Checked
        } else {
            Unchecked
        }
    }

    pub fn vim_enabled(&self) -> bool {
        self.vim_navigation && self.search == SearchMode::Disabled
    }

    pub fn pages_enabled(&self) -> bool {
        self.page_navigation && self.navigation.is_some_and(|view| !view.effective_inline)
    }

    pub fn constraint_error(&self) -> Option<String> {
        let count = self.count();
        if count < self.min {
            Some(format!("Select at least {}", self.min))
        } else if count > self.max {
            Some(format!("Select up to {}", self.max))
        } else {
            None
        }
    }

    fn filter<T>(&mut self, items: &[Item<T>]) {
        self.navigation = None;
        self.visible.clear();
        if self.query.is_empty() {
            self.visible.extend(0..items.len());
        } else {
            if self.search_fields != SearchFields::Label && self.search != SearchMode::Disabled {
                let mut candidates = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    if self.search_fields.label() {
                        candidates.push((index, crate::layout::clean(&item.label)));
                    }
                    if let Some(description) =
                        crate::layout::description::normalized(item.description.as_deref())
                    {
                        candidates.push((index, description));
                    }
                }
                match self.search {
                    SearchMode::Typeahead => {
                        let query = self.query.to_lowercase();
                        let mut matched = vec![false; items.len()];
                        for (index, text) in candidates {
                            matched[index] |= text.to_lowercase().contains(&query);
                        }
                        self.visible.extend(
                            matched
                                .into_iter()
                                .enumerate()
                                .filter_map(|(i, matched)| matched.then_some(i)),
                        );
                    }
                    #[cfg(feature = "fuzzy")]
                    SearchMode::Fuzzy => {
                        self.matcher.set_pattern(self.query.as_str());
                        let texts: Vec<_> =
                            candidates.iter().map(|(_, text)| text.as_str()).collect();
                        let mut scores: Vec<Option<u16>> = vec![None; items.len()];
                        for found in self.matcher.match_list(&texts) {
                            let owner = candidates[found.index as usize].0;
                            scores[owner] = Some(
                                scores[owner].map_or(found.score, |score| score.max(found.score)),
                            );
                        }
                        let mut ranked: Vec<_> = scores
                            .into_iter()
                            .enumerate()
                            .filter_map(|(index, score)| score.map(|score| (index, score)))
                            .collect();
                        // Aggregate before sorting so multiple matching fields never duplicate or reorder ties.
                        ranked.sort_unstable_by(|(left, a), (right, b)| {
                            b.cmp(a).then_with(|| left.cmp(right))
                        });
                        self.visible
                            .extend(ranked.into_iter().map(|(index, _)| index));
                    }
                    SearchMode::Disabled => unreachable!(),
                }
            } else {
                match self.search {
                    SearchMode::Disabled => self.visible.extend(0..items.len()),
                    SearchMode::Typeahead => {
                        let query = self.query.to_lowercase();
                        self.visible
                            .extend(items.iter().enumerate().filter_map(|(i, item)| {
                                item.label.to_lowercase().contains(&query).then_some(i)
                            }));
                    }
                    #[cfg(feature = "fuzzy")]
                    SearchMode::Fuzzy => {
                        // Frizbee's default ranks by score then original index, keeping ties predictable.
                        self.matcher.set_pattern(self.query.as_str());
                        let labels: Vec<_> = items.iter().map(|i| i.label.as_str()).collect();
                        self.visible.extend(
                            self.matcher
                                .match_list(&labels)
                                .into_iter()
                                .map(|m| m.index as usize),
                        );
                    }
                }
            }
        }
        if !self.groups.is_empty() {
            // Membership belongs to original identities, not the current query or fuzzy score order.
            let mut matched = vec![false; items.len()];
            for &index in &self.visible {
                matched[index] = true;
            }
            for group in &self.groups {
                if matched[group.start] {
                    matched[group.clone()].fill(true);
                } else if matched[group.start + 1..group.end]
                    .iter()
                    .any(|matched| *matched)
                {
                    matched[group.start] = true;
                }
            }
            self.visible = matched
                .into_iter()
                .enumerate()
                .filter_map(|(index, matched)| matched.then_some(index))
                .collect();
        }
        if !self.active.is_some_and(|i| self.visible.contains(&i)) {
            self.active = self.visible.first().copied();
        }
    }

    pub fn apply<T>(&mut self, action: Action, items: &[Item<T>]) -> Outcome {
        let previous_active = self.active;
        self.feedback = None;
        match action {
            Action::Cancel => return Outcome::Cancel,
            Action::Escape if self.query.is_empty() => return Outcome::Cancel,
            Action::Escape => {
                self.query.clear();
                self.filter(items);
            }
            Action::Text(c) => {
                self.query.push(c);
                self.filter(items);
            }
            Action::Backspace => {
                self.query.pop();
                self.filter(items);
            }
            Action::Move(delta) if !self.visible.is_empty() => {
                let pos = self
                    .active
                    .and_then(|a| self.visible.iter().position(|i| *i == a))
                    .map(|pos| {
                        (pos as isize + delta).rem_euclid(self.visible.len() as isize) as usize
                    });
                let next = pos.unwrap_or(if delta < 0 { self.visible.len() - 1 } else { 0 });
                self.active = Some(self.visible[next]);
                if let Some(confirmation) = &mut self.confirmation {
                    confirmation.interacted = true;
                }
            }
            Action::Page(direction) if self.pages_enabled() => {
                let view = self.navigation.unwrap();
                let target = if direction < 0 {
                    view.page_up
                } else {
                    view.page_down
                };
                if let Some(target) = target.filter(|index| self.visible.contains(index)) {
                    self.active = Some(target);
                }
            }
            Action::Toggle => {
                if let Some(i) = self.active {
                    let range = self
                        .groups
                        .iter()
                        .find(|group| group.start == i)
                        .map_or(i..i + 1, |group| group.start + 1..group.end);
                    let select = self.selection(i) != crate::SelectionState::Checked;
                    let added = self.selected[range.clone()]
                        .iter()
                        .filter(|selected| !**selected)
                        .count();
                    if !select || self.count() + added <= self.max {
                        self.selected[range].fill(select);
                    } else {
                        self.feedback = Some(format!("Select up to {}", self.max));
                    }
                }
            }
            Action::Invert => {
                // A true complement must include hidden items, even when the result exceeds the maximum.
                // Headers are ordered: walk them once rather than scan every group for every row.
                let mut headers = self.groups.iter().map(|group| group.start).peekable();
                for (index, selected) in self.selected.iter_mut().enumerate() {
                    if headers.peek() == Some(&index) {
                        headers.next();
                    } else {
                        *selected = !*selected;
                    }
                }
            }
            Action::Confirm => {
                if self.multiple {
                    if (self.min..=self.max).contains(&self.count()) {
                        return Outcome::Accept;
                    }
                    self.feedback = self.constraint_error();
                } else if self.active.is_some() {
                    return Outcome::Accept;
                }
            }
            Action::Choose(index) if !self.multiple && self.visible.contains(&index) => {
                self.active = Some(index);
                if let Some(confirmation) = &mut self.confirmation {
                    confirmation.interacted = true;
                    if confirmation.wait_for_newline {
                        return Outcome::Continue;
                    }
                }
                return Outcome::Accept;
            }
            _ => {}
        }
        if self.active != previous_active {
            self.navigation = None;
        }
        if self.multiple && self.count() > self.max {
            self.feedback = self.constraint_error();
        }
        Outcome::Continue
    }
}

pub(crate) fn validate_shortcuts(
    length: usize,
    search: SearchMode,
    shortcuts: &[(char, usize)],
) -> Result<()> {
    if !shortcuts.is_empty() && search != SearchMode::Disabled {
        return Err(Error::Configuration(
            "choice shortcuts require disabled search; disable search or remove the shortcuts"
                .into(),
        ));
    }
    for (position, &(key, index)) in shortcuts.iter().enumerate() {
        if !key.is_ascii_graphic() || index >= length {
            return Err(Error::Configuration("shortcuts need printable ASCII keys (excluding Space) and valid original item indices".into()));
        }
        if shortcuts[..position]
            .iter()
            .any(|(other, _)| other.eq_ignore_ascii_case(&key))
        {
            return Err(Error::Configuration(format!(
                "shortcut '{key}' is duplicated; remove or change one binding (keys are case-insensitive)"
            )));
        }
    }
    Ok(())
}

pub(crate) fn validate<T>(
    items: &[Item<T>],
    default: usize,
    defaults: &[usize],
    min: usize,
    max: usize,
) -> Result<()> {
    if items.is_empty() {
        return Err(Error::Empty);
    }
    if default >= items.len() || defaults.iter().any(|i| *i >= items.len()) {
        return Err(Error::Configuration(
            "default index exceeds the item list".into(),
        ));
    }
    if min > max || min > items.len() {
        return Err(Error::Configuration(
            "selection bounds are impossible".into(),
        ));
    }
    if items.iter().filter(|i| i.selected).count() > max {
        return Err(Error::Configuration(
            "preselection exceeds the maximum".into(),
        ));
    }
    Ok(())
}

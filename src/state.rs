use crate::{Error, Result, keyboard::Action};

/// How option labels are searched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchMode {
    /// Printable keys are ignored.
    #[default]
    Disabled,
    /// Case-insensitive substring matching in input order.
    Typeahead,
    /// Frizbee score order, with input order breaking ties. Requires `fuzzy`.
    #[cfg(feature = "fuzzy")]
    Fuzzy,
}

// Identity is the immutable vector position; filtering only rearranges indices.
pub(crate) struct Item<T> {
    pub value: T,
    pub label: String,
    pub description: Option<String>,
    pub selected: bool,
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
    #[cfg(feature = "fuzzy")]
    matcher: frizbee::Matcher,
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
            #[cfg(feature = "fuzzy")]
            matcher: frizbee::Matcher::new("", &frizbee::Config::default()),
        }
    }

    pub fn count(&self) -> usize {
        self.selected.iter().filter(|v| **v).count()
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
        self.visible.clear();
        if self.query.is_empty() {
            self.visible.extend(0..items.len());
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
        if !self.active.is_some_and(|i| self.visible.contains(&i)) {
            self.active = self.visible.first().copied();
        }
    }

    pub fn apply<T>(&mut self, action: Action, items: &[Item<T>]) -> Outcome {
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
                    .unwrap_or(0);
                let next = (pos as isize + delta).rem_euclid(self.visible.len() as isize) as usize;
                self.active = Some(self.visible[next]);
            }
            Action::Toggle => {
                if let Some(i) = self.active {
                    if self.selected[i] || self.count() < self.max {
                        self.selected[i] = !self.selected[i];
                    } else {
                        self.feedback = Some(format!("Select up to {}", self.max));
                    }
                }
            }
            Action::Invert => {
                // A true complement must include hidden items, even when the result exceeds the maximum.
                self.selected.iter_mut().for_each(|v| *v = !*v);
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
            _ => {}
        }
        if self.multiple && self.count() > self.max {
            self.feedback = self.constraint_error();
        }
        Outcome::Continue
    }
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

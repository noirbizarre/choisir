use crate::{CounterPosition, Error, Result, layout::clean};
use std::cmp::Ordering;
use unicode_segmentation::UnicodeSegmentation;

type Compare<T> = fn(&T, &T) -> Option<Ordering>;

pub(super) struct Constraints<T> {
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    pub counter: CounterPosition,
    // Installed only by String builders, without imposing text traits on other Input values.
    pub text: Option<fn(&T) -> &str>,
    minimum: Option<T>,
    maximum: Option<T>,
    minimum_text: Option<String>,
    maximum_text: Option<String>,
    compare: Option<Compare<T>>,
    #[cfg(feature = "regex")]
    pattern: Option<String>,
    #[cfg(feature = "regex")]
    matcher: Option<regex::Regex>,
}

impl<T> Default for Constraints<T> {
    fn default() -> Self {
        Self {
            min_length: None,
            max_length: None,
            counter: CounterPosition::None,
            text: None,
            minimum: None,
            maximum: None,
            minimum_text: None,
            maximum_text: None,
            compare: None,
            #[cfg(feature = "regex")]
            pattern: None,
            #[cfg(feature = "regex")]
            matcher: None,
        }
    }
}

#[derive(Default)]
pub(super) struct Presentation {
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    pub counter: CounterPosition,
    pub default_length: Option<usize>,
    pub hint: String,
}

impl Presentation {
    pub fn count(&self, draft: &str) -> (String, bool) {
        let count = if draft.is_empty() {
            self.default_length.unwrap_or(0)
        } else {
            draft.graphemes(true).count()
        };
        let text = match self.max_length.or(self.min_length) {
            Some(limit) => format!("{count}/{limit}"),
            None => count.to_string(),
        };
        let valid = self.min_length.is_none_or(|min| count >= min)
            && self.max_length.is_none_or(|max| count <= max);
        (text, valid)
    }
}

fn length_hint(min: Option<usize>, max: Option<usize>) -> Option<String> {
    match (min, max) {
        (Some(min), Some(max)) if min == max => Some(format!("Use exactly {min} characters")),
        (Some(min), Some(max)) => Some(format!("Use between {min} and {max} characters")),
        (Some(min), None) => Some(format!("Use at least {min} characters")),
        (None, Some(max)) => Some(format!("Use at most {max} characters")),
        (None, None) => None,
    }
}

impl<T> Constraints<T> {
    pub fn set_minimum(&mut self, value: T)
    where
        T: PartialOrd + ToString,
    {
        self.minimum_text = Some(clean(&value.to_string()));
        self.minimum = Some(value);
        self.compare = Some(T::partial_cmp);
    }

    pub fn set_maximum(&mut self, value: T)
    where
        T: PartialOrd + ToString,
    {
        self.maximum_text = Some(clean(&value.to_string()));
        self.maximum = Some(value);
        self.compare = Some(T::partial_cmp);
    }

    pub fn prepare(&mut self, default: Option<&T>) -> Result<Presentation> {
        if let (Some(min), Some(max)) = (self.min_length, self.max_length)
            && min > max
        {
            return Err(Error::InputConfiguration(format!(
                "minimum length {min} exceeds maximum length {max}"
            )));
        }
        if let Some(compare) = self.compare {
            for (name, bound) in [("minimum", &self.minimum), ("maximum", &self.maximum)] {
                if let Some(bound) = bound
                    && compare(bound, bound) != Some(Ordering::Equal)
                {
                    return Err(Error::InputConfiguration(format!(
                        "{name} value is not comparable with itself (for example, NaN)"
                    )));
                }
            }
            if let (Some(min), Some(max)) = (&self.minimum, &self.maximum)
                && !matches!(compare(min, max), Some(Ordering::Less | Ordering::Equal))
            {
                return Err(Error::InputConfiguration(format!(
                    "minimum value {} exceeds or is incomparable with maximum value {}",
                    self.minimum_text.as_deref().unwrap(),
                    self.maximum_text.as_deref().unwrap()
                )));
            }
        }
        let mut hints: Vec<_> = length_hint(self.min_length, self.max_length)
            .into_iter()
            .collect();
        #[cfg(feature = "regex")]
        if let Some(pattern) = &self.pattern {
            // Check the standalone source first: anchoring must never repair an invalid user pattern.
            regex::Regex::new(pattern)
                .map_err(|error| Error::InputConfiguration(format!("invalid pattern: {error}")))?;
            let matcher = regex::Regex::new(&format!(r"\A(?:{pattern})\z"))
                .or_else(|_| {
                    // A trailing verbose-mode comment can swallow our closing group; terminate that comment.
                    regex::Regex::new(&format!("\\A(?:{pattern}\n)\\z"))
                })
                .map_err(|error| {
                    Error::InputConfiguration(format!(
                        "cannot compile whole-string pattern: {error}"
                    ))
                })?;
            self.matcher = Some(matcher);
            hints.push(format!("Match pattern: {}", clean(pattern)));
        }
        match (&self.minimum_text, &self.maximum_text) {
            (Some(min), Some(max)) => {
                hints.push(format!("Value between {min} and {max} (inclusive)"))
            }
            (Some(min), None) => hints.push(format!("Value at least {min}")),
            (None, Some(max)) => hints.push(format!("Value at most {max}")),
            (None, None) => {}
        }
        Ok(Presentation {
            min_length: self.min_length,
            max_length: self.max_length,
            counter: self.counter,
            // Count the actual typed default, not its sanitized ghost/display representation.
            default_length: default
                .and_then(|value| self.text.map(|text| text(value).graphemes(true).count())),
            hint: hints.join("; "),
        })
    }

    pub fn validate(&self, value: &T) -> std::result::Result<(), String> {
        if let Some(text) = self.text {
            let text = text(value);
            let count = text.graphemes(true).count();
            if self.min_length.is_some_and(|min| count < min)
                || self.max_length.is_some_and(|max| count > max)
            {
                return Err(length_hint(self.min_length, self.max_length).unwrap());
            }
            #[cfg(feature = "regex")]
            if self
                .matcher
                .as_ref()
                .is_some_and(|pattern| !pattern.is_match(text))
            {
                return Err(format!(
                    "Value must match pattern: {}",
                    clean(self.pattern.as_deref().unwrap())
                ));
            }
        }
        if let Some(compare) = self.compare {
            if let Some(min) = &self.minimum
                && !matches!(
                    compare(value, min),
                    Some(Ordering::Greater | Ordering::Equal)
                )
            {
                return Err(format!(
                    "Value must be at least {}",
                    self.minimum_text.as_deref().unwrap()
                ));
            }
            if let Some(max) = &self.maximum
                && !matches!(compare(value, max), Some(Ordering::Less | Ordering::Equal))
            {
                return Err(format!(
                    "Value must be at most {}",
                    self.maximum_text.as_deref().unwrap()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(feature = "regex")]
impl Constraints<String> {
    pub fn set_pattern(&mut self, pattern: String) {
        self.pattern = Some(pattern);
        self.text = Some(String::as_str);
    }
}

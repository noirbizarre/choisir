use crate::{Error, Result, backend::Backend};
use std::cell::RefCell;

// Erasing the type preserves its destructor without requiring Clone, Send or a public guard trait.
pub(crate) trait Guard {}
impl<T> Guard for T {}
type Factory<'a> = dyn FnMut() -> Result<Box<dyn Guard + 'a>> + 'a;

/// A reusable application policy acquiring one fallible RAII guard per interaction.
///
/// Attach with a widget's `prompt_session` builder. Configuration preparation and
/// terminal attendance are checked first. The guard then spans initial formatting,
/// all input/retries, reporting, and terminal cleanup/cursor-restoration attempts.
/// It is released before returning the result or propagating a panic.
///
/// Factories can borrow local managers or return owning guards. They cannot lend
/// references into a manager owned inside their own FnMut receiver; use an external
/// manager or an owning handle instead. Factories must roll back partial acquisition
/// on error/panic, and returned guards must not panic in Drop. Nested pause semantics
/// belong to the application. The factory borrow ends before the prompt body starts.
///
/// ```
/// use choisir::{PromptSession, Select};
/// let prompts = PromptSession::new(|| Ok::<_, std::convert::Infallible>(()));
/// let menu = Select::new().prompt_session(&prompts).item(7, "Choice");
/// ```
pub struct PromptSession<'resource> {
    factory: RefCell<Box<Factory<'resource>>>,
}

impl<'resource> PromptSession<'resource> {
    /// Store an acquisition factory, mapping failures to Error::LifecycleAcquisition.
    /// Only the error message is retained; errors need ToString, not a static source lifetime.
    /// Each successful guard is owned and dropped exactly once by its interaction.
    pub fn new<F, G, E>(mut factory: F) -> Self
    where
        F: FnMut() -> std::result::Result<G, E> + 'resource,
        G: 'resource,
        E: ToString,
    {
        Self {
            factory: RefCell::new(Box::new(move || {
                factory()
                    .map(|guard| Box::new(guard) as Box<dyn Guard + 'resource>)
                    .map_err(|error| Error::LifecycleAcquisition(error.to_string()))
            })),
        }
    }
}

pub(crate) trait Lifecycle {
    fn acquire(&self) -> Result<Box<dyn Guard + '_>>;
}
pub(crate) type LifecycleRef<'a> = Option<&'a dyn Lifecycle>;

impl Lifecycle for PromptSession<'_> {
    fn acquire(&self) -> Result<Box<dyn Guard + '_>> {
        let guard = {
            let mut factory = self.factory.try_borrow_mut().map_err(|_| Error::LifecycleAcquisition(
                "the acquisition factory was re-entered; finish acquisition before starting another prompt".into(),
            ))?;
            factory()?
        };
        // Do not lend the RefMut through the guard: nested prompts may reuse this policy.
        Ok(guard)
    }
}

pub(crate) fn with_guard<R>(
    backend: &dyn Backend,
    policy: LifecycleRef<'_>,
    run: impl FnOnce() -> Result<R>,
) -> Result<R> {
    if !backend.attended() {
        return Err(Error::NotTerminal);
    }
    let _guard = match policy {
        Some(policy) => Some(policy.acquire()?),
        None => None,
    };
    // The closure owns widget cleanup sessions, which must drop before the application resumes output.
    run()
}

#[cfg(test)]
mod tests;

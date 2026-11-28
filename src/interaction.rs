use crate::{
    CounterPosition, Error, Result, keyboard, render,
    state::{Item, Outcome, State},
};
use console::{Key, Term};
use dialoguer::theme::Theme;

// The guard restores cursor visibility even if formatting or terminal I/O fails.
struct Cursor<F: FnMut()>(F);
impl<F: FnMut()> Drop for Cursor<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

// Scripted closures exercise the production event loop without a terminal framework.
pub(crate) fn drive<T>(
    items: &[Item<T>],
    state: &mut State,
    mut read: impl FnMut() -> Result<Key>,
    mut draw: impl FnMut(&State) -> Result<()>,
) -> Result<bool> {
    loop {
        draw(state)?;
        let key = read()?;
        let action = keyboard::decode_for_state(key, state);
        match state.apply(action, items) {
            Outcome::Accept => return Ok(true),
            Outcome::Cancel => return Ok(false),
            Outcome::Continue => {}
        }
    }
}

pub(crate) fn run<T>(
    term: &Term,
    items: &[Item<T>],
    state: &mut State,
    prompt: &str,
    theme: &dyn Theme,
    counter: CounterPosition,
) -> Result<bool> {
    if !term.is_term() {
        return Err(Error::NotTerminal);
    }
    let _cursor = Cursor(|| {
        let _ = term.show_cursor();
        let _ = term.flush();
    });
    term.hide_cursor()?;
    let mut previous = 0;
    let result = drive(
        items,
        state,
        || Ok(term.read_key_raw()?),
        |state| {
            let (rows, cols) = term.size();
            let frame = render::frame(
                items,
                state,
                prompt,
                theme,
                rows as usize,
                cols as usize,
                counter,
            )?;
            term.flush()?;
            term.clear_last_lines(previous)?;
            previous = 0;
            // A single write avoids presenting partially drawn rows on unbuffered terminals.
            term.write_line(&frame.join("\n"))?;
            previous = frame.len();
            term.flush()?;
            Ok(())
        },
    );
    // Always attempt frame cleanup; an original failure is more informative than a cleanup failure.
    let cleanup = term.flush().and_then(|()| term.clear_last_lines(previous));
    let accepted = result?;
    cleanup?;
    if accepted
        && state
            .confirmation
            .as_ref()
            .is_none_or(|confirmation| confirmation.report)
    {
        term.write_line(&render::summary(items, state, prompt, theme)?)?;
    }
    term.flush()?;
    Ok(accepted)
}

#[cfg(test)]
mod tests {
    use super::Cursor;
    use std::cell::Cell;

    #[test]
    fn cursor_restoration_runs_on_normal_return_and_unwinding() {
        let restored = Cell::new(0);
        {
            let _guard = Cursor(|| restored.set(restored.get() + 1));
        }
        assert_eq!(restored.get(), 1);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = Cursor(|| restored.set(restored.get() + 1));
            panic!("theme panic");
        }));
        assert!(result.is_err());
        assert_eq!(restored.get(), 2);
    }
}

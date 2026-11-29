use choisir::{Confirm, ConfirmPosition, Input, MultiSelect, PromptLayout, PromptSession, Select};
use indicatif::{MultiProgress, ProgressBar, ProgressDrawTarget, ProgressFinish};
use std::{io, thread, time::Duration};

const INTERVAL: Duration = Duration::from_millis(80);

// This application adapter owns one spinner, a known stderr target and tick interval.
// Apps with nested pauses or concurrent application writers supply their own depth-aware manager.
struct ProgressPause<'a> {
    multi: &'a MultiProgress,
    bar: &'a ProgressBar,
}
impl<'a> ProgressPause<'a> {
    fn acquire(multi: &'a MultiProgress, bar: &'a ProgressBar) -> io::Result<Self> {
        bar.disable_steady_tick();
        // Establish rollback before the first fallible operation so a failed clear cannot leave ticking disabled.
        let guard = Self { multi, bar };
        multi.clear()?;
        // Change the manager target, not the bar's target, to retain its MultiProgress association.
        multi.set_draw_target(ProgressDrawTarget::hidden());
        Ok(guard)
    }
}
impl Drop for ProgressPause<'_> {
    fn drop(&mut self) {
        self.multi.set_draw_target(ProgressDrawTarget::stderr());
        self.bar.enable_steady_tick(INTERVAL);
    }
}

fn progress(bar: &ProgressBar, message: &'static str) {
    bar.set_message(message);
    bar.force_draw();
    thread::sleep(Duration::from_millis(900));
}

fn main() -> choisir::Result<()> {
    let multi = MultiProgress::new();
    let bar = multi.add(ProgressBar::new_spinner().with_finish(ProgressFinish::AndClear));
    bar.enable_steady_tick(INTERVAL);
    let prompts = PromptSession::new(|| ProgressPause::acquire(&multi, &bar));

    progress(&bar, "Preparing prompts");
    let project = Select::new()
        .prompt_session(&prompts)
        .with_prompt("Project")
        .items([("alpha", "Alpha"), ("beta", "Beta")])
        .interact()?;
    progress(&bar, "Preparing name");
    let name: String = Input::new()
        .prompt_session(&prompts)
        .with_prompt("Name")
        .default("demo".to_owned())
        .interact()?;
    progress(&bar, "Preparing checks");
    let checks = MultiSelect::new()
        .prompt_session(&prompts)
        .with_prompt("Checks")
        .items([("fmt", "Formatting"), ("test", "Tests")])
        .min(1)
        .interact()?;
    progress(&bar, "Preparing confirmation");
    let proceed = Confirm::new()
        .prompt_session(&prompts)
        .with_prompt("Proceed?")
        .layout(PromptLayout {
            confirm_position: ConfirmPosition::Below,
            ..Default::default()
        })
        .default(false)
        .interact_opt()?;

    bar.disable_steady_tick();
    bar.finish_and_clear();
    println!("Project: {project}; name: {name}; checks: {checks:?}; proceed: {proceed:?}");
    Ok(())
}

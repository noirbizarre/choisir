<h1 align="center">choisir</h1>

<p align="center"><strong>A toolkit for interactive terminal choices, built on Dialoguer.</strong></p>

<p align="center">
  <a href="https://github.com/noirbizarre/choisir/actions/workflows/ci.yaml">
    <img src="https://github.com/noirbizarre/choisir/actions/workflows/ci.yaml/badge.svg" alt="CI">
  </a>
  <a href="https://codecov.io/gh/noirbizarre/choisir">
    <img src="https://codecov.io/gh/noirbizarre/choisir/graph/badge.svg" alt="Codecov">
  </a>
  <a href="https://crates.io/crates/choisir">
    <img src="https://img.shields.io/crates/v/choisir" alt="crates.io">
  </a>
  <img src="https://img.shields.io/github/v/release/noirbizarre/choisir" alt="Release">
  <img src="https://img.shields.io/github/license/noirbizarre/choisir" alt="License">
</p>

---

**choisir** adds typed text input, searchable selections and button confirmations to the [dialoguer](https://github.com/console-rs/dialoguer) ecosystem.
Give each owned value an independent label and optional description.
No `Clone` or `Display` implementation required.

Use **choisir** for Input, Select, MultiSelect and keyboard-navigable Confirm buttons, **dialoguer** for Password and themes,
and **console** for terminal capabilities.

**Writing a shell script?** The optional [`choisir` command-line tool](#command-line-tool) provides the same prompts,
plus a spinner and a progress bar.

## Installation

```bash
cargo add choisir
# Optional fuzzy search:
cargo add choisir --features fuzzy
# Optional whole-string input patterns:
cargo add choisir --features regex
```

Rust **1.89+**, edition 2024. No default features. The `fuzzy` feature adds
[Frizbee](https://github.com/saghen/frizbee) (crate name `frizbee`); without it Frizbee is not compiled.
Choisir's fuzzy search does not use Dialoguer's `fuzzy-select` feature or `fuzzy-matcher`.
The independent `regex` feature enables Input pattern constraints using Rust's `regex` crate.
Neither regex nor Frizbee is compiled without its feature.
Theme forwarding for upstream Dialoguer Password/FuzzySelect has separate opt-in compatibility features;
`dialoguer-fuzzy-select` enables upstream `fuzzy-matcher` without changing choisir's search backend.

## Command-line tool

```bash
brew install noirbizarre/tap/choisir           # Homebrew, on macOS and Linux
paru -S choisir-bin                            # Arch Linux, or your AUR helper of choice
cargo binstall choisir                         # Executable from the GitHub release
cargo install --locked choisir --features cli  # Compiled from source
```

Or download the executable for your platform from the
[latest release](https://github.com/noirbizarre/choisir/releases/latest).

```bash
name=$(choisir input --prompt "Project name" --min-length 2)
token=$(choisir password --prompt "API token")
environment=$(choisir select --prompt Environment dev staging production)
git branch --format='%(refname:short)' | choisir multi-select --prompt Branches --search fuzzy
choisir confirm "Deploy to $environment?" && ./deploy.sh
choisir spin --title Installing -- npm ci
./copy-files.sh | choisir progress --total 120
```

Prompts are drawn on stderr and results are written to stdout. Exit codes tell an answer, a cancelled prompt and an
error apart. See the [command-line tool guide](docs/cli.md) for the exit codes, JSON choices and a complete script.

The library does not depend on the tool: without the `cli` feature, none of its dependencies are compiled.

## Usage

```rust
use choisir::{MultiSelect, SearchMode, Select};

fn main() -> choisir::Result<()> {
    let port = Select::new()
        .with_prompt("Listen on")
        .item_with_description(8080_u16, "Development", "Local HTTP")
        .item_with_description(443, "Production", "Public HTTPS")
        .default(0)
        .search(SearchMode::Typeahead)
        .interact()?;

    let checks = MultiSelect::new()
        .with_prompt("Checks to run")
        .items([("fmt", "Formatting"), ("lint", "Clippy"), ("test", "Tests")])
        .defaults(&[0, 2])
        .min(1)
        .max(2)
        .interact()?;

    println!("Port: {port}; checks: {checks:?}");
    Ok(())
}
```

Builders consume `self`; interactions move values out without cloning. Defaults use **zero-based original
input indices**. Multiple selections are always returned in original input order, regardless of search ranking.
Preselected indices may repeat. Preselection below the minimum is allowed; above the maximum is an error.

**MultiSelect:** filter the list, invert all options with Ctrl+A, then clear the filter to see that hidden options
were included. Run `mise run example multi_select_invert`.

![Multiple selection and global inversion through a filter](docs/assets/multi-select.gif)

### Search

| Mode | Behavior |
| --- | --- |
| `SearchMode::Disabled` | Default; printable text is ignored unless bound to an enabled navigation key or choice shortcut. |
| `SearchMode::Typeahead` | Case-insensitive contiguous substring matching, input order. |
| `SearchMode::Fuzzy` | Requires `fuzzy`; Frizbee ranks matches by score, ties use input order. |

Text immediately edits the query; there is no activation key or query-language syntax. Labels are searched by default;
matched text is highlighted in yellow, with no separate search field.
Descriptions remain contextual unless explicitly enabled for search. Clearing a query restores input order.
Filtering never discards
checked state. The highlighted original item stays highlighted if still present in the results.

**Typeahead:** filter destinations with a contiguous query, edit it with Backspace, and navigate before accepting.
Run `mise run example select_typeahead`.

![Typeahead single selection](docs/assets/select.gif)

**Fuzzy search:** type `cgt` to match the noncontiguous letters in `cargo test`, then accept the result.
Run `mise run example select_fuzzy` (the task enables the optional `fuzzy` feature).

![Noncontiguous fuzzy matching and accepted command](docs/assets/select-fuzzy.gif)

Choose fields independently of the algorithm and description layout:

```rust
use choisir::{SearchFields, SearchMode, Select};

let menu = Select::new().with_prompt("Service")
    .item_with_description(1, "API", "Public HTTP endpoint")
    .item_with_description(2, "Cache", "Redis storage")
    .search(SearchMode::Typeahead)
    .search_fields(SearchFields::LabelAndDescription);
```

`SearchFields::Label` is the default; `Description` searches descriptions alone, and `LabelAndDescription`
matches the whole query independently against either field. There is no concatenation or cross-field token syntax.
Opt-in scopes search sanitized labels and normalized, trimmed descriptions, matching displayed content;
Label retains historical original-label matching. Missing/empty descriptions contribute no candidate.
Fuzzy search uses each item's best field score, with original input order breaking ties, and never duplicates an item.
Matching searchable fields are highlighted in yellow; descriptions retain their independent base style.
Summaries always use labels only. Run `mise run example select_search_fields`.

### Keyboard

| Key | Select | MultiSelect |
| --- | --- | --- |
| Up / Down | Navigate, wrapping | Navigate, wrapping |
| Left / Right | Navigate inline choices, wrapping | Ignored |
| Enter | Confirm highlighted item | Confirm if constraints are satisfied |
| Printable characters | Search when enabled; activate configured shortcuts otherwise | Search when enabled, except Space |
| Backspace | Remove last query character | Remove last query character |
| Escape | Clear query; cancel if empty | Clear query; cancel if empty |
| Ctrl+C | Cancel | Cancel |
| Space | Query text when searching | Toggle highlighted item |
| Ctrl+A / Home | Ignored | Invert **all** items, including hidden results |
| j / k | Next/previous with `.vim_navigation(true)` and search disabled | Same |
| PageUp / PageDown | Clamped viewport-sized jumps with `.page_navigation(true)` in vertical layouts | Same |

Home is an inversion alias because console reports Ctrl+A as Home on Unix. Tab/Ctrl+I has no binding.
MultiSelect reserves Space for selection, so its search query cannot contain spaces.

#### Optional navigation

`.vim_navigation(true)` enables lowercase `j` (next/down) and `k` (previous/up). With typeahead or fuzzy search,
they remain query text, including when starting an empty query; Vim hints are then omitted. Uppercase J/K are not
navigation aliases. Shortcut keys conflicting with effective Vim bindings are rejected before interaction.

`.page_navigation(true)` enables PageUp/PageDown independently of Vim or search. Jumps use the **actual option-body
row budget** after help/counters/hints are fitted, accounting for descriptions and multiline item themes. They move
focus through approximately one screen of neighboring options and stop at the first/last result; arrows still wrap.
Oversized items allow at least one-item progress. These are focus jumps in the existing active-anchored viewport,
not persistent page boundaries. Actual horizontal inline layouts ignore paging; vertical fallbacks enable it.

Each successful redraw refreshes page targets, including after filtering and resize. Paging never toggles checks;
hidden selections persist, and MultiSelect results remain in original input order. Additional navigation hints wrap
when needed and yield space to options in tiny terminals.

```bash
mise run example select_vim
mise run example multi_select_pages
```

![Vim keys, paging with hidden selections, and label/description search](docs/assets/advanced-selection.gif)

### Constraints and cancellation

MultiSelect hides the counter by default and displays a red message below the choices only when a constraint is unmet.
The message disappears once the count is valid. Optional counters use the compact `1/3` format,
green when valid and red otherwise:

```rust
use choisir::{CounterPosition, MultiSelect};

let selection = MultiSelect::new()
    .with_prompt("Services")
    .item(1, "API")
    .item(2, "Worker")
    .counter(CounterPosition::Prompt); // Same line, immediately after the question
// Other positions: CounterPosition::None (default) or CounterPosition::Footer
// Footer counters appear on the same line, immediately before the keybindings.
```

Options are indented by one space. Space cannot add beyond the maximum,
but can always deselect. Inversion is a true global complement, so it can temporarily exceed the maximum;
feedback explains the problem, and Enter is blocked until the count is valid. With no search results,
MultiSelect still supports inversion and confirmation of existing valid selections.

`interact()` reports cancellation as `Error::Cancelled`. Use `interact_opt()` for `Ok(None)` instead.
An empty option list, invalid original indices, impossible bounds or excessive preselection are configuration
errors, checked before opening a terminal. Terminal and custom-theme failures are typed errors implementing
`miette::Diagnostic` with recovery hints.

**Selection limits:** Enter rejects too few selections, and Space stops adding options at the maximum.
Run `mise run example multi_select_constraints`.

![Selection constraints](docs/assets/constraints.gif)

### Payload-free error reporting

Use `Error::kind()` to classify failures without inspecting configuration strings, counts or underlying I/O errors.
The returned `ErrorKind` is owned and copyable; its Display and Debug output contain only library-owned category text.
For application-controlled wording, match the kind and handle future categories conservatively:

```rust
use choisir::{Error, ErrorKind};

fn public_message(error: &Error) -> &'static str {
    match error.kind() {
        ErrorKind::Cancelled => "The prompt was cancelled.",
        ErrorKind::NotTerminal => "An interactive terminal is required.",
        // Future kinds remain failures rather than being treated as cancellation or success.
        _ => "The prompt could not be completed.",
    }
}
```

The original `Error` still retains detailed Display, Debug, source chains and miette diagnostics for trusted debugging.
In channels that must exclude payloads, format only the kind or application-owned wording. Calling `kind()` does not
redact the original error or undo formatting performed before classification. Category wording and numeric
discriminants are not serialization or protocol identifiers; scripted-session kinds require the `testing` feature.

### Accepted-answer reporting

All four widgets report accepted answers by default. Use `.report(false)` on Select or MultiSelect to clear
the complete interactive frame and return the same owned values **without formatting or printing a summary**:

```rust
use choisir::{MultiSelect, Select};

let repository = Select::new().items([("work", "Work"), ("personal", "Personal")]).report(false);
let checks = MultiSelect::new().items([("fmt", "Formatting"), ("lint", "Lint")]).report(false);
```

The setting applies to stderr and explicit-terminal interactions, including optional variants. Validation,
cancellation, selection order, terminal cleanup and cursor restoration are unchanged. A disabled summary's
custom Theme hook is never invoked, so its formatting errors cannot fail an accepted selection.
`.report(true)` restores the default; application output remains under your control.

Run `mise run example selection_reporting` for two silent selections followed by application-owned output.
Its custom theme deliberately rejects summary formatting, demonstrating that disabled hooks are skipped.

![Silent selection reporting, validation retries and application-owned output](docs/assets/selection-reporting.gif)

### Grouped multiple selections

Use `MultiSelectItem::section` for linked section/leaf checkboxes. Only leaves
own values; accepting returns selected values in original leaf order, without
requiring `Clone` or `Display`:

```rust,no_run
use choisir::{MultiSelect, MultiSelectItem, SearchMode, SelectItem};

let keys = MultiSelect::new()
    .choice(MultiSelectItem::section("User", [
        SelectItem::new("user.email", "Email"),
        SelectItem::new("user.name", "Name"),
    ]))
    .search(SearchMode::Typeahead)
    .interact()?;
# Ok::<(), choisir::Error>(())
```

Space on an unchecked or partially checked section selects every child; Space
on a checked section clears them. A partial section has a `◩` marker. Hidden
children remain members: searching never changes what a section toggles.
Matching children retain their section header; matching a section shows its
children. Grouped search preserves input order, including with fuzzy matching.
Empty sections do not toggle. Counters, bounds, inversion and summaries count
only leaves; group selection exceeding the maximum is rejected atomically.
Defaults use flattened row indices (headers included) but may only select leaves.

For richer rows, `.render_item(...)` receives a `MultiSelectRow` with stable
identity, sanitized label, focus, section flag and derived `SelectionState`.
Return `RowSpan` fragments to style names, annotations and values independently.
The callback supplies the complete row, including focus and checkbox markers.
Each span's text is sanitized; embedded ANSI cannot style it. Use
`.highlight_matches()` on label spans to retain query highlighting across their
concatenated text while leaving context unchanged. Span styles are restored after highlights. Descriptions still
use the configured layout, and filtering and summaries use original item labels.
Flat widgets without a renderer retain their existing theme behavior.

### Option descriptions

`item_with_description` keeps explanatory text separate from the label and typed value for both widgets.
Descriptions are dimmed and placed on an indented row by default; choose `DescriptionPosition::Inline`
through the same `PromptLayout` that configures question help, counters and keyboard hints:

```rust
use choisir::{DescriptionPosition, PromptLayout, Select};

let selection = Select::new()
    .with_prompt("Project shape")
    .with_help("Choose a Rust project structure")
    .layout(PromptLayout {
        description_position: DescriptionPosition::Inline,
        ..Default::default()
    })
    .item_with_description(1, "Library", "A public Rust API")
    .item_with_description(2, "Binary", "A command-line application");
```

Inline descriptions share one physical row with their label, using ` - ` by default. The full themed label
(including focus marker and checkbox) gets priority; the remaining description is truncated with `…` as needed.
If the complete separator plus description output cannot fit, the description is omitted. CJK, combining marks
and emoji are truncated at grapheme boundaries. Inline descriptions do not wrap, even with heading wrapping enabled.

Configure `description_style` and `description_separator` independently of question/help styling.
`DescriptionPosition::Below` retains the separate, clipped description row. `PromptLayout::legacy()` restores
plain Below descriptions as well as its existing heading policy. Empty or sanitized-empty descriptions add no
separator or extra row, and untrusted description/separator content is sanitized before styling.

Descriptions stay dim for focused/unfocused and checked/unchecked rows without recoloring labels or yellow
search matches. **Search uses labels by default; accepted summaries always use labels only**.
Duplicate labels can carry different
descriptions and values, and defaults/selections retain original input identity and result order.

`DescriptionPosition::Inline` differs from `Select::inline()`, which requests horizontal choices.
A visible nonempty description forces those choices back to a vertical list in either description mode.
Multiline item themes retain their rows and display the description Below for that item.

```bash
mise run example select_descriptions
mise run example multi_select_descriptions
mise run example description_layouts
```

![Below, inline, custom and legacy descriptions with horizontal fallback](docs/assets/description-layouts.gif)

![Inline descriptions combined with prompt help, counters, constraints and filtering](docs/assets/described-multi-select.gif)

### Prompt help and layout

Input, Select, MultiSelect and Confirm share `.with_help(...)` and `.layout(PromptLayout)` builders. The question and
help remain separate metadata; help defaults to dim text on the heading, before the theme's suffix:

```text
Package - Choose the terminal package to include ›
```

```rust
use choisir::{ContextPosition, PromptLayout, Select};

let selection = Select::new()
    .with_prompt("Package")
    .with_help("Choose the terminal package to include")
    .layout(PromptLayout {
        help_position: ContextPosition::Footer,
        keybindings_position: ContextPosition::Hidden,
        ..Default::default()
    })
    .items([(1, "console"), (2, "dialoguer")]);
```

`ContextPosition` works independently for help, keyboard hints, and proactive limit guidance:

| Position | Presentation |
| --- | --- |
| `Inline` | Part of the heading, before its theme-generated suffix. |
| `Above` | Above the question. |
| `Below` | Below the heading, before vertical options or Below Confirm controls; after combined inline controls. |
| `Footer` | After choices and validation, before footer keybindings. |
| `Hidden` | Omitted without changing behavior or keybindings. |

`PromptLayout` defaults to inline help, footer keybindings, and hidden proactive constraint hints. Configure
`help_style` with a console Style and `help_separator` (default `" - "`) for independently styled annotations.
Set `constraint_hints_position` to show guidance such as “Select between 1 and 2” while the selection is valid.
An invalid count still displays its red error below the choices; redundant guidance is suppressed.
Counters retain their `.counter(...)` placement even when keybindings are moved or hidden.

With no help, the existing compact presentation is retained. `HeadingOverflow::Auto` wraps headings with visible
help or inline context; `Wrap` and `Truncate` provide explicit policies. `PromptLayout::legacy()` places help above
the question and uses truncating selection headings. Confirm's combined inline question/buttons block continues to wrap;
with separately placed controls, `Truncate` clips only the standalone heading. Controls always retain bounded wrapping.
Wrapping uses Unicode word and grapheme boundaries, so combining marks and emoji are not split across rows.
Tiny terminals give interaction priority over optional context.

Missing, empty or sanitized-whitespace-only help adds neither a separator nor a blank row. Question, help and
separator text are sanitized before library styling. Inline help does not inherit the question's bold/color
attributes; normal Dialoguer theme hooks still own the question, prefix and suffix. Custom themes should retain
inline ANSI styles, as they do for highlighted search matches.

**Completed summaries always omit help, counters, limit guidance and keyboard hints**, retaining only the
question and accepted values. Help is not searchable option content and does not affect selection identity.

```bash
mise run example select_help
mise run example prompt_layouts
mise run example multi_select_layout
mise run example confirm_help
```

![Help placements, independent styling and legacy layout](docs/assets/prompt-layouts.gif)

![Below-heading help, prompt counter and optional limit guidance](docs/assets/layout-constraints.gif)

### Typed text input

`Input<'a, T = String>` parses submitted text with `FromStr`. Parsed values need neither `Clone` nor `Display`;
only `.default(T)` and configuring value bounds require `ToString`. Accepting a default returns the original value without
reparsing its display text:

```rust
use choisir::Input;

fn main() -> choisir::Result<()> {
    let owner: String = Input::new()
        .with_prompt("GitHub owner")
        .default("noirbizarre".to_owned())
        .interact()?;
    let port: u16 = Input::new()
        .with_prompt("Port")
        .default(8080)
        .validate_with(|port: &u16| {
            if *port >= 1024 { Ok(()) } else { Err("Use a port of at least 1024") }
        })
        .interact()?;
    println!("Owner: {owner}; port: {port}");
    Ok(())
}
```

The dim **ghost default is outside the editable buffer**: typing replaces the preview immediately, and deleting
back to empty restores it. Left/Right/Home/End do not turn the preview into editable text.
Use `.with_initial_text("edit-me")` for actual editable prefill, with the cursor initially at its end.
`.show_default(false)` hides the preview without disabling default acceptance.

Empty Enter accepts the configured default; without one it is rejected unless `.allow_empty(true)` is set.
Parsing and validation still apply to allowed empty submissions. **Whitespace is literal input**, never trimmed
or treated as an empty buffer. `.validate_with(...)` accepts Dialoguer's `InputValidator<T>`, including mutable
closures with borrowed captures. Validators accumulate in registration order and stop at the first rejection.
Parse and validation errors appear in the prompt, retaining the draft and cursor for correction.

The single-line editor supports Unicode grapheme-aware Left/Right, Home/End, Backspace and Delete. Long text
scrolls horizontally while the returned value retains the entire buffer. Q and Space are ordinary text;
Up/Down and Tab/Ctrl+I are ignored. Escape/Ctrl+C return `Error::Cancelled`, or `None` from `interact_opt()`
and `interact_on_opt()`. `interact_text()` and `interact_text_on()` are aliases for the same editor.

Input uses the shared help styles and context placement. `InputPosition::Auto` keeps editing inline without
visible help/guidance and places it below the heading when help or configured constraint guidance is visible.
Explicit `Inline` and `Below` preferences
are available; an inline prefix that leaves no editing space falls back below. Configure presentation with:

```rust
use choisir::{DefaultDisplay, Input, InputPosition, PromptLayout};

let input = Input::<String>::new().with_prompt("Owner").layout(PromptLayout {
    input_position: InputPosition::Below,
    input_default_display: DefaultDisplay::Ghost,
    input_ghost_style: console::Style::new().for_stderr().dim(),
    ..Default::default()
});
```

`DefaultDisplay::Hint` delegates the default hint to the theme instead of drawing a ghost.
`PromptLayout::legacy()` selects Inline editing with Hint defaults and above-question help.
Oversized hints and optional context may be omitted to preserve editing space. Summaries contain only the
question and accepted text; `.report(false)` clears the prompt without formatting or printing a summary.

Custom themes use Dialoguer's `format_input_prompt` and `format_input_prompt_selection` hooks. For exact
Below placement, the input formatter must preserve the layout-owned trailing newline in its prompt argument;
the editor origin is measured from the actual formatted output, including theme-generated rows and suffixes.
Using MinimalTheme with **Dialoguer's** Input retains Dialoguer's own editing/default behavior.

#### Built-in input constraints

String inputs support inclusive `.min_length(usize)` and `.max_length(usize)` limits, counted in **Unicode
graphemes**, matching editing behavior. Typed inputs support inclusive `.min_value(T)` and `.max_value(T)`
bounds; only those builders require `PartialOrd + ToString`. String value bounds compare lexicographically.

```rust
use choisir::{ContextPosition, CounterPosition, Input, PromptLayout};

let name = Input::new().with_prompt("Project name")
    .min_length(3).max_length(12)
    .counter(CounterPosition::Footer)
    .layout(PromptLayout {
        constraint_hints_position: ContextPosition::Below,
        ..Default::default()
    });
let port = Input::new().with_prompt("Port")
    .min_value(1024_u16).max_value(65535).default(8080);
```

With `--features regex`, String inputs also accept `.pattern("[a-z][a-z0-9-]*")`. Patterns use Rust regex syntax
and must match the **whole original string**, not just a substring, even with multiline flags. Unicode classes
and inline flags are supported. Repeating a bound or pattern builder replaces that setting.

Checks run **on Enter**: empty/default policy, parsing when needed, then length, pattern, value bounds, and
custom validators. Editing remains unrestricted; failures retain the draft and cursor. Original typed defaults
undergo the same checks without being reparsed. Invalid defaults/prefill can be replaced interactively.
Reversed bounds, incomparable bounds such as NaN, and invalid patterns return `Error::InputConfiguration`
before terminal access. Length zero does not implicitly enable empty input; `.allow_empty(true)` is still required
when no default is configured. Whitespace remains literal.

Constraint hints use `constraint_hints_position` and `help_style`, hidden by default. Rejection feedback replaces
proactive guidance until the content changes, while Auto editing placement stays stable. Summaries omit both
guidance and counters. Numeric bounds work without the regex feature.

`.counter(...)` is available on String inputs and hidden by default. Prompt counters appear on the question
heading before the theme suffix; Footer counters share footer keybindings or occupy their own footer row.
The live display uses `count/max`, `count/min` for minimum-only limits, or just `count` without length limits.
It counts the full draft, or the **original String default** when the draft is empty, even if the ghost is hidden.
Green/red reflects only length bounds; it never runs regex matching, parsing or custom validators.

```bash
mise run example input_basic
mise run example input_help
mise run example input_typed
mise run example input_layouts
mise run example input_initial_text
mise run example input_optional
mise run example input_constraints
mise run example input_pattern   # mise enables all features, including regex
```

![Typing a shorter value replaces the ghost default](docs/assets/input-ghost.gif)

![Validation retry and restoring the ghost by clearing the draft](docs/assets/input-validation.gif)

![Automatic and explicit editor placement, hint defaults and legacy layout](docs/assets/input-layouts.gif)

![Length counters, value bounds and whole-string pattern rejection and retries](docs/assets/input-constraints.gif)

### Confirmation buttons

`Confirm` returns a boolean and presents padded, filled Yes/No buttons, with a green Y and red N.
Left/Right or Up/Down moves focus; Enter confirms. Y/N accepts immediately, ignoring case:

```rust
use choisir::Confirm;

fn main() -> choisir::Result<()> {
    let answer: bool = Confirm::new()
        .with_prompt("Are you sure?")
        .default(false)
        .interact()?;
    println!("Confirmed: {answer}");
    Ok(())
}
```

The constructors and builders mirror Dialoguer 0.12's `Confirm`: `new`, `with_theme`, `with_prompt`, `default`,
`report`, `show_default`, and `wait_for_newline`, plus `Clone` and the four `interact*` methods.
For most callers, replacing `use dialoguer::Confirm` with `use choisir::Confirm` is sufficient.
Return types use `choisir::Result` rather than `dialoguer::Result`; explicit error annotations must reflect that.

`ConfirmPosition::Inline` is the default. MinimalTheme keeps the complete Yes/No pair beside the question when
it fits; otherwise **both buttons move together to the next row**. When even an empty row is too narrow for
the pair, ordinary word/grapheme wrapping keeps controls within the terminal bounds.

Select `ConfirmPosition::Below` to always put the marker and buttons below the heading, with or without help:

```rust
use choisir::{Confirm, ConfirmPosition, PromptLayout};

let confirmation = Confirm::new()
    .with_prompt("Enable CI")
    .with_help("Add a GitHub Actions workflow")
    .layout(PromptLayout {
        confirm_position: ConfirmPosition::Below,
        ..Default::default()
    });
```

```text
Enable CI - Add a GitHub Actions workflow
›    Yes       No
```

The buttons retain their filled styling and visible focus. Long headings wrap above the controls.
With Below controls, `ContextPosition::Below` help and keyboard hints sit between the heading and buttons;
Above and Footer context retain their usual positions. Inline controls retain their combined-block context
ordering even when the pair wraps. Accepted summaries remain compact `Question · Yes/No`, without help.

Custom confirmation formatters must preserve the supplied layout-owned newline and private boundary exactly
once for Below placement. This lets choisir retain multiline theme output without parsing labels or styling.
Formatters that discard or transform that boundary receive a configuration error; preserve the prompt argument
verbatim or select Inline. Nonbreaking spaces connect the default button faces and gap as a single wrapping
unit; custom themes can use them for equivalent grouping. They occupy ordinary space-width cells.

Like Dialoguer, a new confirmation has no default: Enter waits for an explicit choice. `.default(false)` makes
Enter choose No. `.show_default(false)` hides the initial highlight while retaining the configured default.
`.report(false)` clears the prompt without reporting the accepted answer. `.wait_for_newline(true)` makes Y/N
change the focused answer and requires Enter to submit it; arrow navigation always requires Enter.

`interact()` returns `bool` and ignores Escape/Q. `interact_opt()` returns `Option<bool>` and allows immediate
cancellation with Escape/Q, including when waiting for Enter. Ctrl+C returns `Error::Cancelled` for strict
interaction and `None` for optional interaction rather than terminating the application.

Button presentation uses Dialoguer's `format_confirm_prompt` and `format_confirm_prompt_selection` theme hooks.
MinimalTheme exposes `confirm_selected_style`, `confirm_unselected_style`, `confirm_yes_style`, and
`confirm_no_style`. With styles disabled, a textual focus indicator remains visible.

```bash
mise run example inline_confirm
mise run example confirm_options
mise run example confirm_layouts
```

![Confirmation navigation, Below placement and keeping both buttons together on overflow](docs/assets/inline-confirm.gif)

### Other inline choices

For arbitrary typed choices, `Select::inline()` places a small set of choices beside the question.
`Select::shortcuts(&[('c', 0), ('e', 1)])` binds case-insensitive ASCII keys to original input indices for
immediate confirmation. Shortcuts require disabled search and unique printable ASCII keys (excluding Space).
Nonempty descriptions in either description position, multiline item themes or insufficient width fall back
to the vertical layout.
These general-purpose inline choices use the select-item theme hook; Confirm uses its own confirmation hooks.

### Item-associated shortcuts

`SelectItem<T>` owns a value, label, optional description and shortcut. Filter or reorder complete definitions
before insertion; choisir resolves their indices so an omitted option cannot shift another item's key:

```rust
use choisir::{Select, SelectItem};

enum Action { Skip, Absorb, Diff }
let writable = false;
let choices = [
    Some(SelectItem::new(Action::Skip, "Skip").shortcut('s')),
    writable.then(|| SelectItem::new(Action::Absorb, "Absorb").shortcut('a')),
    Some(SelectItem::new(Action::Diff, "Diff").with_description("Inspect changes").shortcut('d')),
].into_iter().flatten();
let menu = Select::new().choices(choices).default(0);
```

Use `.choice(definition)` for one complete item, or `.item_with_shortcut(value, label, key)` for convenience.
Values require no `Clone`, `Display` or `Eq`. Existing `.item(...)`, tuple `.items(...)` and positional
`.shortcuts(&[(key, index)])` remain available; defaults still refer to the **final supplied input order**.

Keys are case-insensitive printable ASCII excluding Space, require disabled search and accept immediately
without Enter. Associated keys are merged in insertion order before positional keys; repeating `.shortcuts(...)`
replaces only positional bindings. Duplicate keys across either source are errors, even for the same target;
different aliases for one target are allowed. Effective j/J/k/K conflicts are errors when Vim navigation is enabled.
Hints show the effective bindings. MultiSelect does not acquire immediate-submit shortcuts.

Run `mise run example select_item_shortcuts`: when Absorb is omitted, `a` has no action and `d`/`D` still chooses Diff.

![Associated shortcuts retain their actions after conditional omission](docs/assets/item-shortcuts.gif)

### Dialoguer themes and terminals

The default `choisir::theme::MinimalTheme` uses a bold question in the terminal's default foreground,
a blue `›` suffix and no `?` prefix,
a yellow `>` focus marker, neutral unchecked boxes and labels, and green checked boxes and values.
Focus does not recolor a label.
Yellow search matches retain their highlighting within checked values.
Once answered, the blue `›` becomes a blue `·`, with no colon separator. Selection and input values are green;
confirmation answers are green for Yes and red for No.

![MinimalTheme with independent focus and selection styles](docs/assets/minimal-theme.gif)

Each style is configurable through ordinary console styles:

```rust
use choisir::{MultiSelect, theme::MinimalTheme};

let theme = MinimalTheme {
    focus_style: console::Style::new().for_stderr().cyan(),
    ..Default::default()
};
let selection = MultiSelect::new().with_theme(&theme).item(1, "API");
```

Pass any `&dyn dialoguer::theme::Theme` with `.with_theme(&theme)`, including Dialoguer's `SimpleTheme` or
`ColorfulTheme`. MinimalTheme applies the same question and answer styling to Dialoguer's Confirm and Input,
with filled confirmation buttons. Dialoguer's password hooks delegate to the input formatters.
Theme formatting alone does not add arrow navigation to `dialoguer::Confirm`; use `choisir::Confirm` for that.
choisir uses Dialoguer 0.12 and console 0.16. The standard select/multiselect theme hooks format prompts,
options, errors and final answers; descriptions, match highlighting and help use choisir's compact default layout.
See `dialoguer_confirm` for custom Confirm labels beside a choisir widget.

![Dialoguer Input alongside choisir Confirm using MinimalTheme](docs/assets/dialoguer-prompts.gif)

Run `mise run example dialoguer_prompts` to see Dialoguer Input alongside choisir Confirm.

#### Custom label formatting

For different colors, change MinimalTheme's style fields. For different formatting within a label, use
`theme::ThemeDecorator` to override the relevant hooks and inherit the remaining behavior. The
[`custom_theme` example](examples/custom_theme.rs) colors only a checked service's name green; its annotation
stays neutral, dim and italic, while the preset supplies the yellow focus marker and styled checkbox.
Those intentional label parts participate in search and summaries. Use `item_with_description` for explanatory
text that should instead remain separate, independently styled, excluded from search by default and omitted from summaries.

Set the wrapped theme's base label styles to neutral so it does not color the whole label:

```rust
use choisir::theme::MinimalTheme;

let base = MinimalTheme {
    selected_label_style: console::Style::new(),
    unselected_label_style: console::Style::new(),
    ..Default::default()
};
```

Apply custom formatting **inside the Theme hook**: option labels are sanitized before being passed to the theme.
Formatting created by the hook is preserved, including inline console styles. A decorator forwards every
unmodified supported hook to the same hook on its borrowed base, avoiding accidental Dialoguer defaults:

```rust
use choisir::theme::{MinimalTheme, ThemeDecorator};

let base = MinimalTheme::new();
let theme = ThemeDecorator::new(&base).on_error(|base, writer, error| {
    base.format_error(writer, &format!("Please retry: {error}"))
});
```

Overrides receive the immediate base, original writer and original hook arguments and return `fmt::Result`.
They can borrow local state; repeated registrations replace that hook's override, and decorators can be nested.
Forwarding is **exact-hook**: `on_prompt` does not intercept a separately forwarded Select heading, nor does
`on_input_selection` implicitly override Select summaries. Use the corresponding hook or logical roles below.
Raw hooks are trusted formatters: their arguments may already contain styled context, highlights and
layout-owned newlines/private boundaries. Preserve that structure when forwarding.

All 15 unconditional Dialoguer 0.12 hooks are supported. Enable `dialoguer-password` to forward the two Password
hooks, or `dialoguer-fuzzy-select` for the two upstream FuzzySelect hooks. Each also exposes matching override
builders. Enable the corresponding **choisir** feature even if Dialoguer features are enabled elsewhere through
Cargo feature unification; otherwise exact optional-hook forwarding is outside the helper's guarantee.
These compatibility features do not add choisir Password/FuzzySelect widgets or replace Frizbee.

```bash
mise run example custom_theme
```

#### Logical display-text transformations

All four choisir widgets accept `.display_text(&callback)` for plain-text replacements before styling/layout.
This is distinct from raw Theme overrides and is the safe place for application-owned path abbreviation:

```rust
use choisir::{Input, theme::DisplayRole};

let home = String::from("/home/demo");
let display = |role, text: &str| match role {
    DisplayRole::AcceptedAnswer => format!("accepted {}", text.replace(&home, "~")),
    _ => text.replace(&home, "~"),
};
let input = Input::new().with_prompt("Directory under /home/demo")
    .default("/home/demo/projects".to_owned()).display_text(&display);
```

| Role | Logical content |
| --- | --- |
| `Question` | The question alone, during interaction and in accepted summaries. |
| `OptionLabel` | Interactive Select/MultiSelect labels before match highlighting. |
| `DefaultPreview` | Input ghost or Hint text, never the actual default. |
| `AcceptedAnswer` | Each selected original label, or Input's original accepted reporting text. |

Callback input and output are sanitized plain text; ordinary spaces remain. Help, descriptions, counters,
guidance, errors, live editable text and prefill are not rewritten. The callback never receives renderer-owned
newlines or private markers, so Below Input/Confirm structure and cursor placement stay intact. Confirm's
boolean/button wording remains theme-owned; use its focused raw hook overrides when needed.

Transformations affect display copies only: values, typed defaults, validators, constraints, length counters,
selection identity and searchable source text remain original. Highlights are recomputed on replacements;
an original-source match removed by abbreviation can remain visible without a highlighted match. Accepted
answers start from original reporting text, not already-transformed labels/previews. `report(false)` skips
summary transformations as well as summary hooks/output.

Callbacks must produce predictable results and may run repeatedly for redraw, resize and page measurement.
They borrow local state without a `'static`, Clone or Send/Sync requirement. Logical callbacks apply to choisir
widgets; direct Dialoguer consumers can use the decorator's raw overrides instead. The library supplies no
path abbreviation or credential classification policy.

Run `mise run example display_text` to compare abbreviated previews with original returned values and search data.

![Role-aware display rewriting, original search data and unmodified typed defaults](docs/assets/display-text.gif)

#### Terminal interaction

Interaction uses stderr by default. `interact_on(&console::Term)` and `interact_on_opt` support another terminal.
Unattended terminals return an error. Lists scroll within terminal height; labels/descriptions are sanitized
and truncated to available display width. Resizing is reflected on the next keypress. In very small terminals,
contextual rows are omitted to keep the highlighted option visible.

## Prompt lifecycle guards

`PromptSession` stores an application-owned fallible RAII guard factory and acquires a fresh guard for each
interaction. Share it across all four widgets with `.prompt_session(&prompts)`; ordinary, explicit-terminal and
scripted methods use the same policy. This is separate from `testing::ScriptSession`, which supplies input/output.

```rust
use choisir::{Confirm, PromptSession, Select};

// Replace this no-op factory with the application's fallible progress.pause() or resource acquisition.
let prompts = PromptSession::new(|| Ok::<_, std::convert::Infallible>(()));
let selection = Select::new().prompt_session(&prompts).items([(1, "Continue"), (2, "Inspect")]);
let confirmation = Confirm::new().prompt_session(&prompts).with_prompt("Proceed?");
```

Ordering is explicit:

1. Prepare and validate the builder configuration.
2. Reject unattended terminals.
3. Acquire the application guard once, before initial theme/display callbacks or any choisir terminal mutation.
4. Run drawing/input and answer-validation retries, clear the frame and report the accepted answer if enabled.
5. Finish widget cleanup, including cursor-restoration attempts, then drop the application guard.

Invalid builders and unattended terminals never invoke the factory. Render-dependent errors, such as a custom
theme losing Confirm's Below boundary, happen inside the guard because they require formatting. Cancellation,
`report(false)`, I/O/theme failures, script exhaustion and normal panic unwinding still release the guard after
cleanup attempts. Existing primary-error precedence and best-effort destructor failures are unchanged; successful
terminal restoration cannot be guaranteed when terminal I/O fails. Caller diagnostics printed after return are
outside the lifecycle scope.

Factory errors become `Error::LifecycleAcquisition` with diagnostic code `choisir::lifecycle::acquire`; their
messages are retained, without requiring a static boxed source error. Failed acquisition draws nothing and
consumes no input. Factories must roll back their own partial suspension on error/panic, and returned guards
must not panic in Drop. A factory re-entered before it returns reports a typed acquisition error.

Factories and guards can borrow local managers or own handles, without Clone, Send/Sync or `'static` requirements.
The factory borrow ends before the prompt body runs, allowing nested prompts when the application's pause manager
supports them. Pause depth, ticker scheduling and restoration policy belong to the application. A factory cannot
lend a guard borrowing a manager it owns inside its FnMut receiver; borrow an external manager or return an owning
guard instead. Cloning Confirm borrows the same policy, acquiring independently per interaction.

The runnable [`progress_session` example](examples/progress_session.rs) adapts an indicatif spinner using a guard
that stops ticking, clears progress fallibly, hides its target and restores it after prompt cleanup. Indicatif is
**dev-only**, never a normal library dependency. The example owns one spinner and a known target; applications
with nesting/concurrent writers supply their own synchronization. Suspend separately for external commands or
Dialoguer Password prompts. No async runtime or global hook registration is involved.

```bash
mise run example progress_session
```

![External progress pauses throughout prompts and resumes after their completed reports](docs/assets/progress-session.gif)

## Deterministic widget tests

Enable the dependency-free `testing` feature in a dev-dependency:

```bash
cargo add --dev choisir --features testing
```

`testing::ScriptSession` feeds semantic `Key` events to **the actual widgets**, including normal validation,
rendering, typed extraction and cleanup. No PTY, private State/Item access, global stdin replacement or
additional runtime dependency is needed:

```rust
use choisir::{Input, Select, testing::{Dimensions, Key, ScriptSession, ScriptStep}};

fn main() -> choisir::Result<()> {
    let mut session = ScriptSession::from_steps([
        Key::Char('d').into(),
        ScriptStep::Resize(Dimensions::new(12, 40)?),
        Key::Enter.into(),
    ]);
    let action = Select::new().item_with_shortcut(7, "Diff", 'd')
        .interact_with_session(&mut session)?;
    let value: String = Input::new().default("original".to_owned())
        .interact_with_session(&mut session)?;
    assert_eq!(action, 7);
    assert_eq!(value, "original");
    session.assert_finished()?;
    assert_eq!(session.transcript().len(), 2);
    Ok(())
}
```

All four widgets expose `interact_with_session` and `interact_with_session_opt`. They preserve owned values
without Clone/Display/Debug bounds and support locally borrowed themes, validators and display callbacks.
Strict Confirm still ignores Escape/Q, optional Confirm permits them, and ordinary cancellation retains its
existing None/`Error::Cancelled` policy. Exhaustion returns **`Error::ScriptExhausted`**, never synthetic Enter,
cancellation, a panic or a blocking stdin fallback. Account for ignored keys and validation retries in scripts.

`ScriptSession::new(keys)` and `from_steps(steps)` collect finite scripts with 24-row, 80-column dimensions.
`.with_dimensions(rows, columns)?` sets the initial/current positive size. Explicit Resize steps redraw without
editing text, clearing feedback or running validators. The initial frame precedes a leading Resize; consecutive
resizes each redraw. Size queries never consume steps. Native terminals still reflect resize on the next key.

Reuse a session for multiple prompts: unread events, dimensions and fault rules persist. `remaining_steps()`
reports unread events; `assert_finished()` explicitly rejects leftovers but does not check unused fault rules.
Each attempt, including invalid configuration, has its own `PromptTranscript`. `transcript()` returns an owned
snapshot, including destructor cleanup, so previous snapshots remain unchanged when the session is reused.

Frames represent successful interactive draws after their final flush, not summaries. They include physical
rows, dimensions and Input's zero-based editable cursor; other widgets have no editable cursor position.
Use `frame.plain_rows()` for portable assertions: raw ANSI reflects the existing theme/console color policy.
The backend does not mutate process-global color settings. Summary output appears in operation records.

Inject read failures with `ScriptStep::ReadError(io::Error)`. Use
`session.fail_operation(OperationKind::WriteLine, 1, io::Error::other("write failed"))?` for the next selection
frame write, or `OperationKind::Write` for Input content. Occurrences are 1-based after registration, count
all attempts across prompts/cleanup and fire once. Zero, overflow and duplicate pending targets are errors.
Theme failures use real `ThemeDecorator` hooks returning `fmt::Error` or panicking, not a parallel formatter.

Operation records expose attempted categories/payloads and success/failure. Exact incidental Flush/Home/Show
counts and ordering may evolve. Script failures are atomic before effects; they do not simulate native partial
writes or individual syscalls. Best-effort Drop failures remain observable but do not replace the primary
result/panic. Production selection/Confirm sessions now also attempt to clear last-known owned rows on unwind.
Successfully completed summaries remain detached from cleanup ownership.

This complements real-terminal tests. Password echo, terminal attributes, OS signals, stdout/stderr routing,
native partial writes and end-to-end application effects still require appropriate integration coverage.
Password remains Dialoguer-owned.

```bash
mise exec -- cargo run --no-default-features --features testing --example scripted_session
```

## Examples

Run any example through mise (including fuzzy examples), or build them all:

```bash
mise run example select_typeahead
mise run example multi_select_fuzzy
mise run example --help
mise run examples:build
```

Cargo's native example commands also work:

```bash
cargo run --example select_basic
cargo run --example select_help
cargo run --example prompt_layouts
cargo run --example select_typed
cargo run --example select_descriptions
cargo run --example description_layouts
cargo run --example select_typeahead
cargo run --example select_fuzzy --features fuzzy
cargo run --example multi_select_basic
cargo run --example multi_select_preselected
cargo run --example multi_select_constraints
cargo run --example multi_select_layout
cargo run --example multi_select_descriptions
cargo run --example multi_select_fuzzy --features fuzzy
cargo run --example multi_select_invert
cargo run --example dialoguer_confirm
cargo run --example dialoguer_prompts
cargo run --example inline_confirm
cargo run --example confirm_options
cargo run --example confirm_help
cargo run --example minimal_theme
cargo run --example custom_theme
```

### Counter modes

These examples use the same options and constraints so the three layouts are easy to compare:

```bash
mise run example multi_select_counter_none    # Hidden counter (default)
mise run example multi_select_counter_prompt  # After the question
mise run example multi_select_counter_footer  # Before the keybindings
```

Each also runs with `cargo run --example <name>`. Select two or three services to see the error disappear
and, when enabled, the counter turn green.

## Visual documentation

The GIFs in this README record the actual Cargo examples, and those in the
[command-line tool guide](docs/cli.md) record the `choisir` command, using deterministic
[VHS tapes](docs/vhs). VHS is optional and is not needed for builds or tests.
Run `mise run demos` to regenerate all GIFs, or `mise run demo constraints` to regenerate one.
mise provides VHS as a task-local tool.
See [regeneration instructions](CONTRIBUTING.md#terminal-recordings) for prerequisites and commands.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).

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

**choisir** adds typed, searchable selections and button confirmations to the [dialoguer](https://github.com/console-rs/dialoguer) ecosystem.
Give each owned value an independent label and optional description.
No `Clone` or `Display` implementation required.

Use **choisir** for Select, MultiSelect and keyboard-navigable Confirm buttons, **dialoguer** for Input, Password and themes,
and **console** for terminal capabilities.

![Typeahead single selection](docs/assets/select.gif)

![Multiple selection and global inversion through a filter](docs/assets/multi-select.gif)

![Selection constraints](docs/assets/constraints.gif)

## Installation

```bash
cargo add choisir
# Optional fuzzy search:
cargo add choisir --features fuzzy
```

Rust **1.89+**, edition 2024. No default features. The `fuzzy` feature adds
[Frizbee](https://github.com/saghen/frizbee) (crate name `frizbee`); without it Frizbee is not compiled.
Dialoguer's `fuzzy-select` feature and `fuzzy-matcher` are not used.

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

### Search

| Mode | Behavior |
| --- | --- |
| `SearchMode::Disabled` | Default; printable text is ignored unless bound to a choice shortcut. |
| `SearchMode::Typeahead` | Case-insensitive contiguous substring matching, input order. |
| `SearchMode::Fuzzy` | Requires `fuzzy`; Frizbee ranks matches by score, ties use input order. |

Text immediately edits the query; there is no activation key or query-language syntax. Labels are searched;
matched text is highlighted in yellow, with no separate search field.
Descriptions are contextual information only. Clearing a query restores input order. Filtering never discards
checked state. The highlighted original item stays highlighted if still present in the results.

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

Home is an inversion alias because console reports Ctrl+A as Home on Unix. Tab/Ctrl+I has no binding.
MultiSelect reserves Space for selection, so its search query cannot contain spaces.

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
search matches. **Search and accepted summaries use labels only**. Duplicate labels can carry different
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

Select, MultiSelect and Confirm share `.with_help(...)` and `.layout(PromptLayout)` builders. The question and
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
| `Below` | Below the heading, before vertical options; after a combined Confirm/inline-choice row. |
| `Footer` | After choices and validation, before footer keybindings. |
| `Hidden` | Omitted without changing behavior or keybindings. |

`PromptLayout` defaults to inline help, footer keybindings, and hidden proactive constraint hints. Configure
`help_style` with a console Style and `help_separator` (default `" - "`) for independently styled annotations.
Set `constraint_hints_position` to show guidance such as “Select between 1 and 2” while the selection is valid.
An invalid count still displays its red error below the choices; redundant guidance is suppressed.
Counters retain their `.counter(...)` placement even when keybindings are moved or hidden.

With no help, the existing compact presentation is retained. `HeadingOverflow::Auto` wraps headings with visible
help or inline context; `Wrap` and `Truncate` provide explicit policies. `PromptLayout::legacy()` places help above
the question and uses truncating selection headings. Confirm's opaque themed question/buttons block continues to wrap.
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

Shared prompt layout ([#1](https://github.com/noirbizarre/choisir/issues/1)) and structured option descriptions
([#5](https://github.com/noirbizarre/choisir/issues/5)) use the same layout and frame engine. Structured text input,
ghost defaults and conditional editable-line placement remain tracked in [#6](https://github.com/noirbizarre/choisir/issues/6).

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
```

![Filled confirmation buttons with arrow navigation and Y/N shortcuts](docs/assets/inline-confirm.gif)

### Other inline choices

For arbitrary typed choices, `Select::inline()` places a small set of choices beside the question.
`Select::shortcuts(&[('c', 0), ('e', 1)])` binds case-insensitive ASCII keys to original input indices for
immediate confirmation. Shortcuts require disabled search and unique printable ASCII keys (excluding Space).
Nonempty descriptions in either description position, multiline item themes or insufficient width fall back
to the vertical layout.
These general-purpose inline choices use the select-item theme hook; Confirm uses its own confirmation hooks.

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

For different colors, change MinimalTheme's style fields. For different formatting within a label, implement
Dialoguer's `Theme` item hooks and delegate the finished label to a wrapped MinimalTheme. The
[`custom_theme` example](examples/custom_theme.rs) colors only a checked service's name green; its annotation
stays neutral, dim and italic, while the preset supplies the yellow focus marker and styled checkbox.
Those intentional label parts participate in search and summaries. Use `item_with_description` for explanatory
text that should instead remain separate, independently styled, and excluded from search and summaries.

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
Formatting created by the hook is preserved, including inline console styles. Explicitly delegate prompt and
answer-summary hooks too; implementing Theme for a wrapper does not automatically forward its methods.

```bash
mise run example custom_theme
```

#### Terminal interaction

Interaction uses stderr by default. `interact_on(&console::Term)` and `interact_on_opt` support another terminal.
Unattended terminals return an error. Lists scroll within terminal height; labels/descriptions are sanitized
and truncated to available display width. Resizing is reflected on the next keypress. In very small terminals,
contextual rows are omitted to keep the highlighted option visible.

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

The GIFs record the actual Cargo examples using deterministic
[VHS tapes](docs/vhs). VHS is optional and is not needed for builds or tests.
Run `mise run demos` to regenerate all GIFs, or `mise run demo constraints` to regenerate one.
mise provides VHS as a task-local tool.
See [regeneration instructions](CONTRIBUTING.md#terminal-recordings) for prerequisites and commands.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).

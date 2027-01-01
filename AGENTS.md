# AGENTS.md

Notes for anyone — human or otherwise — changing this repository.

## What this project is

Typed Input, selections and filled-button Confirm prompts that complement Dialoguer. Dialoguer owns Password and
the Theme trait; console owns terminal primitives. Input owns a bounded single-line editor and ghost defaults.
Confirm deliberately extends Dialoguer's API with arrows.
Keep selection state independent of filtering and rendering, and
keep Frizbee behind the optional `fuzzy` feature and regex patterns behind `regex`.
This is not a general-purpose terminal UI framework.

The optional `choisir` binary (feature `cli`) exposes these prompts, Dialoguer's Password and Indicatif's progress
to shell scripts. It is a consumer of the public API: a capability it lacks belongs in the library first.

## Non-negotiable invariants

Each of these should be enforced by a hook or a test. An invariant nothing
checks is a comment, and it will be violated.

1. **Values need no Clone or Display bounds** — enforced by `tests/public_api.rs` and widget extraction tests.
2. **Multiple results follow original input order** — enforced by the extraction tests in `src/widgets.rs`.
3. **Filtering preserves identity and global inversion includes hidden options** — enforced by `src/tests.rs`.
4. **Key decoding is centralized and ignores Tab/Ctrl+I** — enforced by the keyboard tests in `src/tests.rs`.
5. **Confirm returns bool and respects Dialoguer-style builders** — enforced by `src/confirm.rs` and public API tests.
6. **Prompt context is separately styled, omitted from summaries and physically cleared** — enforced by
   `src/layout/tests.rs` and session transcript tests in `src/interaction.rs`.
7. **Descriptions retain identity/independent styling, are searched only by opt-in and never enter summaries** —
   enforced by `src/layout/description_tests.rs` and widget extraction tests.
8. **Input ghosts stay outside the draft, defaults retain their typed value and editing preserves graphemes** —
   enforced by `src/input/tests.rs` and `tests/public_api.rs`.
9. **Input cleanup includes rows after the cursor and restores cursor visibility on errors/unwinding** —
   enforced by the operation-based session tests in `src/input/tests.rs`.
10. **Input constraints validate original values on Enter; live counters count graphemes without running validators** —
    enforced by `src/input/tests.rs` and `tests/public_api.rs`; regex APIs/tests are feature-gated.
11. **Associated shortcuts follow owned definitions; page navigation and field search preserve original identities** —
    enforced by widget extraction, keyboard, renderer and session tests.
12. **Display transformations leave source data/structure intact; theme decoration forwards every supported hook exactly**
    — enforced by `src/theme/decorator_tests.rs` and display/layout/Input/widget tests.
13. **Scripted sessions use production widget paths, commit frames only after success and restore owned frames on unwind**
    — enforced by `tests/testing_api.rs` and shared selection/Input session tests; the public API is feature-gated.
14. **Application lifecycle guards acquire after preflight and release after reporting/cleanup attempts exactly once**
    — enforced by `src/lifecycle/tests.rs` and `tests/lifecycle_api.rs`, including errors, nesting and unwinding.
15. **The library never depends on what only the binary needs, and the binary never on `miette/fancy` or `owo-colors`**
    — enforced by `mise run lint:deps`, also in CI.
16. **The binary writes only results to stdout, keeps its documented exit codes and restores the terminal on Ctrl+C**
    — enforced by `tests/cli.rs`, `src/cli/failure.rs` and the real-terminal tests in `tests/cli_terminal.rs`.

## Layout

```text
src/
├── backend.rs      private transport/operation adapter shared by native and scripted widget sessions
├── lib.rs          public exports and crate documentation
├── widgets.rs      consuming typed builders and value extraction
├── confirm.rs      Dialoguer-compatible boolean confirmation builder
├── input.rs        typed text builder, validation and bounded editor/session submodules
├── layout.rs       shared prompt metadata and contextual layout configuration
├── lifecycle.rs    application guard factories and shared preflight/acquisition scope
├── state.rs        option identity, filtering, navigation and constraints
├── keyboard.rs     key-to-action mapping
├── search.rs       substring and Frizbee match positions for highlighting
├── render.rs       Dialoguer-themed frame construction
├── theme.rs        configurable default Dialoguer Theme preset
├── testing.rs      optional finite semantic scripts and owned frame/operation observations
├── interaction.rs  console event loop and cleanup
├── error.rs        typed actionable diagnostics
├── tests.rs        deterministic state, keyboard and layout tests
├── main.rs         the choisir binary: exit code and error rendering
├── cli.rs          its arguments and dispatch
└── cli/            its commands, choice parsing, results, failures and Ctrl+C handling
```

Dependencies point inward. Nothing in the library knows a command exists.
Anything `pub` in `lib.rs` is public API, so keep the surface small and deliberate.
The binary's options, output and exit codes are public too: scripts depend on them.

## Style

**Every non-obvious line carries a comment saying why.** Not what — the code
says what. Ideally naming the failure it prevents. A comment that restates the
code is worse than none.

**Errors are typed and actionable.** `thiserror` and `miette`'s `Diagnostic` for the
library, `miette-console` to render at the binary edge.
`console-colors` decides when to color. A diagnostic must carry the two things the user does not
already know: what specifically failed, and what to do about it. Diagnostic
codes are `choisir::<module>::<kind>`, and a code is a public identifier
users grep for — renaming one is a breaking change.

**Test names are sentences.** `an_unchanged_input_produces_no_output`, not
`test_run_2`. The name should say what would be broken if it failed.

## Commits

Conventional Commits, enforced by Commitizen with Emotional on `commit-msg`. The type becomes a
changelog heading, so choose it as if someone will read it in release notes —
because they will.

## Releases

Driven by gh-ship. Never bump a version or push a tag by hand: `cliff.toml`
derives the version from the commit history, `prepare-release` applies it, and
`.github/ship.yml` is the contract between them. See CONTRIBUTING.md.

## Before you push

Follow [CONTRIBUTING.md's validation guidance](CONTRIBUTING.md#before-you-push)
to choose checks relevant to the change and report any skipped checks in your
handoff or PR description.

## This repository is generated from a template

The toolchain, hooks, CI and release workflows come from
[rust.tpl](https://github.com/noirbizarre/rust.tpl). `mise tpl:update` fetches the
latest render and `mise tpl:merge` applies it. Files carrying template-owned content end with
project-specific section markers: add below them. Global mise tools instead go
between the begin/end project-specific tools markers inside `[tools]`.

Changing template-owned content here fixes it in one repository. Changing it in
the template fixes it in all of them — prefer that.

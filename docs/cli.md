# Command-line tool

The `choisir` executable gives shell scripts the prompts of the Rust library, a spinner and a progress bar.
It is inspired by [Gum](https://github.com/charmbracelet/gum),
whose maintainers and contributors deserve the credit for the idea.

## Installation

```bash
brew install noirbizarre/tap/choisir           # Homebrew, on macOS and Linux
paru -S choisir-bin                            # Arch Linux, or your AUR helper of choice
cargo binstall choisir                         # Executable from the GitHub release
cargo install --locked choisir --features cli  # Compiled from source
```

Or download the executable for your platform from the
[latest release](https://github.com/noirbizarre/choisir/releases/latest). Rust is not needed to run it.

The `cli` feature is optional: Rust projects depending on the library do not compile the tool's dependencies.

## Streams and exit codes

Prompts, spinners and progress bars are drawn on **stderr**. Only results are written to **stdout**, so a script can
capture an answer while the user views the prompt. Do not redirect stderr when prompting.

| Code | Meaning |
| --- | --- |
| 0 | Accepted, or "Yes" |
| 1 | "No" from `confirm` |
| 2 | Invalid arguments, choices or progress updates |
| 3 | No interactive terminal |
| 4 | Terminal, input or output failure |
| 130 | Cancelled |

- Escape and Ctrl+C both cancel. `password` only cancels with Ctrl+C.
- Escape first clears the search text, when there is any.
- A cancelled prompt writes nothing, on either stream.
- `spin` returns the exit code of the command it runs. It returns 127 when the command is not found, and 126 when
  the command cannot be started.

## Colors

Prompts, progress, help and errors are colored in a terminal that supports colors. Options and environment variables
change this. The first matching rule applies, and an empty variable is ignored:

1. `--color` turns colors on, even when the output is redirected. `--no-color` turns them off.
2. `NO_COLOR` turns colors off, whatever its value.
3. `FORCE_COLOR` turns colors on, even when the output is redirected. `0` and `false` turn them off.
4. `CLICOLOR_FORCE` turns colors on, even when the output is redirected, unless it is `0`.
5. `CLICOLOR=0` turns colors off.

Both options work before or after the command name, and cannot be used together. With `spin`, write them before the
command to run: `choisir spin --no-color -- ls --color` passes `--color` to `ls`.

Results written to stdout are never colored. The
[`console-colors` rules](https://github.com/noirbizarre/console-colors/blob/0.3.0/README.md#precedence) list every case.

## Commands

`choisir <command> --help` lists every option.

### Key hints

The list of available keys is shown below a prompt only when it has keys beyond Enter, Escape and the arrows:

- `multi-select`, for Space and Ctrl+A.
- `select` with choice shortcuts, `--pages`, or `--vim` while search is off.

`input`, `confirm` and other `select` prompts show no key list. Use `--show-keys` or `--hide-keys` to override this.

### Ask for text or a number

```bash
name=$(choisir input --prompt "Project name" --min-length 2 --pattern '[a-z-]+')
port=$(choisir input --prompt Port --type integer --min 1024 --default 8080)
```

The user corrects an invalid answer in place: the script only receives a valid one.

Press Enter to accept the default, or type to replace it:

```bash
owner=$(choisir input --prompt "GitHub owner" --default noirbizarre)
echo "Owner: $owner"
```

![Typing a shorter value replaces the default preview](assets/cli-input.gif)

### Ask for a secret

```bash
token=$(choisir password --prompt "API token")
password=$(choisir password --prompt "New password" --confirm)
```

The secret is not displayed: the answered prompt shows `•••`, whatever its length.
It is written to stdout, so always capture it.

The secret stays hidden while the user types, and `--confirm` asks for it a second time:

```bash
token=$(choisir password --prompt "API token")
password=$(choisir password --prompt "New password" --confirm)
echo "Secrets received"
```

![Entering a secret, then a new password and its confirmation](assets/password.gif)

### Ask a yes/no question

```bash
if choisir confirm "Deploy to production?" --default no; then
  ./deploy.sh
fi
```

An `if` treats "No" and a cancelled question alike. Check for 130 to tell them apart.

Choose with the arrow keys or with Y and N. Use `--below` to place the buttons below the question:

```bash
choisir confirm "Are you sure?" --default no && echo "Confirmed"
choisir confirm "Deploy to production?" --default no || echo "Not deployed"
choisir confirm "Add a workflow?" --below --help-text "Runs the tests on GitHub" \
  && echo "Added"
```

![Answering yes/no questions with buttons beside and below the question](assets/cli-confirm.gif)

### Choose from a list

```bash
environment=$(choisir select --prompt Environment dev staging production)
branch=$(git branch --format='%(refname:short)' | choisir select --prompt Branch --search fuzzy)
choisir multi-select --prompt Checks --selected test --min 1 fmt lint test
```

Choices come from the arguments, from stdin (one per line) or from a file with `--input-file`.
On Windows, stdin is not supported: use arguments or `--input-file`.

`--delimiter` separates the value a script receives from the label and description the user views:

```bash
choisir select --prompt Region --delimiter : \
  eu-west-1:Ireland us-east-1:Virginia:"Lowest price"
```

`multi-select` writes the values in their original order, one per line, and nothing when none is checked.
Use `--output-format null` or `--output-format json` when a value can contain a line break.

Filter the choices by typing a part of their label:

```bash
city=$(choisir select --prompt Destination --search typeahead --delimiter : \
  1:Paris 2:Berlin 3:Porto 4:Prague)
echo "City ID: $city"
```

![Filtering destinations by typing, then choosing one](assets/cli-select.gif)

With fuzzy search, the typed characters do not need to be next to each other:

```bash
command=$(choisir select --prompt Command --search fuzzy --delimiter : \
  1:"git status" 2:"git switch" 3:"cargo test" 4:"cargo build")
echo "Command ID: $command"
```

![Typing cgt to find cargo test](assets/cli-select-fuzzy.gif)

Ctrl+A inverts every choice, including those hidden by the search:

```bash
files=$(choisir multi-select --prompt "Files (Ctrl+A inverts even hidden items)" \
  --search typeahead --selected 1 --counter footer --delimiter : \
  1:src/lib.rs 2:src/error.rs 3:README.md 4:Cargo.toml)
echo "File IDs in input order:" $files
```

![Inverting a selection while the list is filtered](assets/cli-multi-select.gif)

Limit how many choices the user can check with `--min` and `--max`:

```bash
services=$(choisir multi-select --prompt "Enable services" --min 2 --max 3 \
  --delimiter : 1:API 2:Worker 3:Scheduler 4:Metrics)
echo "Service IDs:" $services
```

![Enter and Space enforcing the selection limits](assets/cli-constraints.gif)

Start with some choices checked, using `--selected`:

```bash
services=$(choisir multi-select --prompt "Enable services" --search typeahead \
  --selected 1 --min 1 --max 2 --delimiter : \
  1:API 2:Worker 3:Scheduler 4:Metrics)
echo "Service IDs:" $services
```

![Checking and filtering services, starting with one checked](assets/cli-selected.gif)

Move with `j` and `k` using `--vim`. When search is on, `j` and `k` are search text:

```bash
service=$(choisir select --prompt "Vim navigation" --vim --delimiter : \
  api:API worker:Worker metrics:Metrics)
city=$(choisir select --prompt "Search keeps j/k" --vim --search typeahead \
  --delimiter : paris:Paris jaipur:Jaipur kyoto:Kyoto)
echo "Service: $service; city: $city"
```

![Moving with j and k, then typing j to search](assets/cli-vim.gif)

Move through a long list one screen at a time with Page Up and Page Down, using `--pages`:

```bash
services=$(seq -f "Service %02g" 0 29 \
  | choisir multi-select --prompt Services --pages --counter footer)
echo "$services"
```

![Checking services on several pages](assets/cli-pages.gif)

Show descriptions beside the labels with `--descriptions inline`, and search both with `--search-in both`:

```bash
service=$(choisir select --prompt "Search labels or descriptions" \
  --search typeahead --search-in both --descriptions inline --delimiter : \
  1:API:"Public HTTP endpoint" \
  2:Worker:"Background job processing" \
  3:Cache:"Redis cache storage" \
  4:"HTTP logs":"HTTP request history")
echo "Service ID: $service"
```

![Finding a service by its description](assets/cli-descriptions.gif)

Use `--no-summary` to remove a prompt from the screen once it is answered:

```bash
repository=$(choisir select --prompt Repository --no-summary work personal)
checks=$(choisir multi-select --prompt Checks --no-summary --min 1 fmt clippy test)
echo "Repository: $repository; checks:" $checks
```

![Two prompts that leave no summary, followed by the script output](assets/cli-no-summary.gif)

### Describe choices with JSON

`--input-format json` accepts an array of texts, numbers and objects:

```json
[
  "none",
  {"value": 80, "label": "HTTP", "description": "Not encrypted", "shortcut": "h"},
  {"value": 443, "label": "HTTPS", "selected": true}
]
```

- Only `value` is required.
- `shortcut` is a key that immediately accepts the choice. It only applies to `select`, with search off.
- `selected` checks the choice first in `multi-select`, and highlights it first in `select`.
- `multi-select` also accepts sections: `{"section": "Web", "choices": [80, 443]}`.
- With `--output-format json`, values keep their JSON type.

A `shortcut` key accepts its choice immediately. A choice keeps its key when another choice is left out:

```bash
action=$(choisir select --prompt "Writable source" --input-format json <<'JSON'
[
  {"value": "Skip", "shortcut": "s"},
  {"value": "Absorb", "description": "Apply the incoming changes", "shortcut": "a"},
  {"value": "Diff", "description": "Preview the incoming changes", "shortcut": "d"}
]
JSON
)
echo "Action: $action"

action=$(choisir select --prompt "Read-only source" --input-format json <<'JSON'
[
  {"value": "Skip", "shortcut": "s"},
  {"value": "Diff", "description": "Preview the incoming changes", "shortcut": "d"}
]
JSON
)
echo "Action: $action"
```

![Choosing actions with their shortcut keys](assets/cli-shortcuts.gif)

### Show a spinner

```bash
choisir spin --title "Installing dependencies" -- npm ci
```

Output the command writes to the terminal is displayed once it ends, stdout first and then stderr.
Redirected output is not delayed.

For example, to display a spinner for three seconds:

```bash
choisir spin --title "Installing dependencies" -- sleep 3
```

![A spinner displayed while a command runs](assets/spin.gif)

### Show a progress bar

```bash
total=$(ls photos | wc -l)
for photo in photos/*; do
  convert "$photo" "small/$(basename "$photo")"
  echo "+1 $photo"
done | choisir progress --title Resizing --total "$total"
```

Each line moves the bar: `12` moves to 12 and `+1` moves forward by 1. Text after the number is displayed beside
the bar. In Bash, use `set -o pipefail` to detect a failure of the command feeding the bar.

For example, to move the bar through 20 steps:

```bash
for step in {1..20}; do
  sleep 0.2
  echo "+1 photo-$step.jpg"
done | choisir progress --title Resizing --total 20
```

![A progress bar advancing with each line of input](assets/progress.gif)

## Complete script

```bash
#!/usr/bin/env bash
set -euo pipefail

environment=$(choisir select --prompt Environment dev staging production) || exit
services=$(choisir multi-select --prompt Services --min 1 api worker web) || exit
choisir confirm "Deploy to $environment?" || exit

for service in $services; do
  choisir spin --title "Deploying $service" -- ./deploy.sh "$environment" "$service"
done
```

`|| exit` ends the script with the exit code of the prompt, so its caller can also recognize a cancelled prompt.

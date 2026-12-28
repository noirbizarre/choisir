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

## Commands

`choisir <command> --help` lists every option.

### Ask for text or a number

```bash
name=$(choisir input --prompt "Project name" --min-length 2 --pattern '[a-z-]+')
port=$(choisir input --prompt Port --type integer --min 1024 --default 8080)
```

The user corrects an invalid answer in place: the script only receives a valid one.

### Ask for a secret

```bash
token=$(choisir password --prompt "API token")
password=$(choisir password --prompt "New password" --confirm)
```

The secret is not displayed. It is written to stdout, so always capture it.

### Ask a yes/no question

```bash
if choisir confirm "Deploy to production?" --default no; then
  ./deploy.sh
fi
```

An `if` treats "No" and a cancelled question alike. Check for 130 to tell them apart.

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

### Show a spinner

```bash
choisir spin --title "Installing dependencies" -- npm ci
```

Output the command writes to the terminal is displayed once it ends, stdout first and then stderr.
Redirected output is not delayed.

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

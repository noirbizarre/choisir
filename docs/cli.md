# Command-line tool

The `choisir` executable gives scripts the prompts of the Rust library, a spinner and a progress bar.
It works from any language able to run a command. It is inspired by [Gum](https://github.com/charmbracelet/gum),
whose maintainers and contributors deserve the credit for the idea.

## Installation

```bash
cargo install --locked choisir --features cli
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

## From other languages

Capture stdout only, and leave stdin and stderr connected to the terminal.

### Bash

```bash
#!/usr/bin/env bash
set -euo pipefail

environment=$(choisir select --prompt Environment dev staging production) || exit
mapfile -t services < <(choisir multi-select --prompt Services api worker web)

choisir confirm "Deploy ${services[*]} to $environment?" || exit
choisir spin --title Deploying -- ./deploy.sh "$environment" "${services[@]}"
```

### Python

```python
import json
import subprocess
import sys
import tempfile


def select(prompt, choices):
    """Return the chosen value, or None when cancelled."""
    # A file rather than stdin, which also works on Windows.
    with tempfile.TemporaryDirectory() as directory:
        path = f"{directory}/choices.json"
        with open(path, "w", encoding="utf-8") as file:
            json.dump(choices, file)
        result = subprocess.run(
            ["choisir", "select", "--prompt", prompt, "--input-file", path,
             "--input-format", "json", "--output-format", "json"],
            stdout=subprocess.PIPE,
        )
    if result.returncode == 130:
        return None
    result.check_returncode()
    return json.loads(result.stdout)


port = select("Port", [{"value": 80, "label": "HTTP"}, {"value": 443, "label": "HTTPS"}])
if port is None:
    sys.exit("Nothing selected")
print(port + 1)
```

### Go

```go
package main

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"strings"
)

func main() {
	command := exec.Command("choisir", "input", "--prompt", "Name")
	command.Stdin = os.Stdin
	command.Stderr = os.Stderr
	output, err := command.Output()

	var exit *exec.ExitError
	if errors.As(err, &exit) && exit.ExitCode() == 130 {
		fmt.Println("Cancelled")
		return
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Println("Hello", strings.TrimSuffix(string(output), "\n"))
}
```

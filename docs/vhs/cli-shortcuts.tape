Output docs/assets/cli-shortcuts.gif
Set Shell "bash"
Set FontFamily "DejaVu Sans Mono"
Set FontSize 18
Set Columns 90
Set Rows 18
Set Theme "Catppuccin Mocha"
Set TypingSpeed 180ms
Set Framerate 10
Set CursorBlink false
Env PS1 "$ "
Hide
Type "source docs/vhs/setup.bash; clear"
Enter
Type@20ms `action=$(choisir select --prompt "Writable source" --input-format json <<'JSON'`
Enter
Type@20ms `[`
Enter
Type@20ms `  {"value": "Skip", "shortcut": "s"},`
Enter
Type@20ms `  {"value": "Absorb", "description": "Apply the incoming changes", "shortcut": "a"},`
Enter
Type@20ms `  {"value": "Diff", "description": "Preview the incoming changes", "shortcut": "d"}`
Enter
Type@20ms `]`
Enter
Type@20ms `JSON`
Enter
Type@20ms `)`
Enter
Wait+Screen /> .*Skip/
Show
Sleep 2s
Type "a"
Sleep 1s
Hide
Type@20ms `echo "Action: $action"`
Enter
Wait+Screen /Action: Absorb/
Show
Sleep 2s
Hide
Type@20ms `clear`
Enter
Type@20ms `action=$(choisir select --prompt "Read-only source" --input-format json <<'JSON'`
Enter
Type@20ms `[`
Enter
Type@20ms `  {"value": "Skip", "shortcut": "s"},`
Enter
Type@20ms `  {"value": "Diff", "description": "Preview the incoming changes", "shortcut": "d"}`
Enter
Type@20ms `]`
Enter
Type@20ms `JSON`
Enter
Type@20ms `)`
Enter
Wait+Screen /> .*Skip/
Show
Sleep 2s
Type "d"
Sleep 1s
Hide
Type@20ms `echo "Action: $action"`
Enter
Wait+Screen /Action: Diff/
Show
Sleep 2s

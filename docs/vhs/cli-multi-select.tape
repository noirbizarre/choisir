Output docs/assets/cli-multi-select.gif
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
Type@20ms `files=$(choisir multi-select --prompt "Files (Ctrl+A inverts even hidden items)" \`
Enter
Type@20ms `  --search typeahead --selected 1 --counter footer --delimiter : \`
Enter
Type@20ms `  1:src/lib.rs 2:src/error.rs 3:README.md 4:Cargo.toml)`
Enter
Wait+Screen /Enter confirm/
Show
Sleep 1s
Type "src"
Sleep 1s
Ctrl+A
Sleep 1500ms
Backspace 3
Sleep 1s
Enter
Sleep 1s
Hide
Type@20ms `echo "File IDs in input order:" $files`
Enter
Wait+Screen /order: 2 3 4/
Show
Sleep 2s

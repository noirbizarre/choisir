Output docs/assets/input-validation.gif
Set Shell "bash"
Set FontFamily "DejaVu Sans Mono"
Set FontSize 18
Set Columns 90
Set Rows 18
Set Theme "Catppuccin Mocha"
Set TypingSpeed 150ms
Set Framerate 10
Set CursorBlink false
Env PS1 "$ "
Hide
Type "source docs/vhs/setup.bash; clear"
Enter
Type "mise example input_help"
Enter
Wait+Screen /Crate name/
Show
Sleep 1s
Type "bad_value"
Enter
Sleep 1500ms
Backspace 9
Sleep 1500ms
Type "cli"
Sleep 1s
Enter
Sleep 2s

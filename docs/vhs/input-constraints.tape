Output docs/assets/input-constraints.gif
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
Type "mise example input_constraints"
Enter
Wait+Screen /Project name/
Show
Sleep 1s
Type "ab"
Sleep 700ms
Enter
Wait+Screen /error:/
Sleep 1s
Backspace 2
Type "choisir"
Sleep 700ms
Enter
Wait+Screen /Port/
Sleep 700ms
Type "80"
Enter
Wait+Screen /error:/
Sleep 1s
Backspace 2
Type "8081"
Enter
Wait+Screen /Port: 8081/
Sleep 1s
Hide
Type "mise example input_pattern"
Enter
Wait+Screen /Crate identifier/
Show
Sleep 1s
Type "bad_name"
Enter
Wait+Screen /error:/
Sleep 1s
Backspace 8
Type "my-crate"
Sleep 700ms
Enter
Wait+Screen /Identifier: my-crate/
Sleep 1500ms

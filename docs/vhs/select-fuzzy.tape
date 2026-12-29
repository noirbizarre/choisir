Output docs/assets/select-fuzzy.gif
Set Shell "bash"
Set FontFamily "DejaVu Sans Mono"
Set FontSize 18
Set Columns 90
Set Rows 18
Set Theme "Catppuccin Mocha"
Set TypingSpeed 250ms
Set Framerate 10
Set CursorBlink false
Env PS1 "$ "
Hide
Type "source docs/vhs/setup.bash; clear"
Enter
Type "mise example select_fuzzy"
Enter
Wait+Screen /Command/
Show
Sleep 1500ms
Type "cgt"
Wait+Screen /cargo test/
Sleep 2s
Enter
Wait+Screen /Command ID: 3/
Sleep 2s

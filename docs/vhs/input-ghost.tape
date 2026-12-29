Output docs/assets/input-ghost.gif
Set Shell "bash"
Set FontFamily "DejaVu Sans Mono"
Set FontSize 18
Set Columns 90
Set Rows 18
Set Theme "Catppuccin Mocha"
Set TypingSpeed 200ms
Set Framerate 10
Set CursorBlink false
Env PS1 "$ "
Hide
Type "source docs/vhs/setup.bash; clear"
Enter
Type "mise example input_basic"
Enter
Wait+Screen /GitHub owner/
Show
Sleep 1500ms
Type "me"
Sleep 1500ms
Enter
Sleep 2s

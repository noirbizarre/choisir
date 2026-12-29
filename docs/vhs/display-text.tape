Output docs/assets/display-text.gif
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
Type "mise example display_text"
Enter
Wait+Screen /Open ~/
Show
Sleep 1s
Type "demo"
Sleep 1500ms
Escape
Type "beta"
Sleep 1500ms
Enter
Wait+Screen /Directory under ~/
Sleep 1500ms
Enter
Wait+Screen /Directory value:/
Sleep 1s
Wait+Screen /Continue with ~/
Left
Sleep 1500ms
Enter
Wait+Screen /Continue: Some/
Sleep 1500ms

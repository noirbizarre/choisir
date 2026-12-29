Output docs/assets/prompt-layouts.gif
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
Type "mise example prompt_layouts"
Enter
Wait+Screen /Inline help/
Show
Sleep 1500ms
Enter
Wait+Screen /Above help/
Sleep 1500ms
Enter
Wait+Screen /Below help/
Sleep 1500ms
Enter
Wait+Screen /Footer help/
Sleep 1500ms
Enter
Wait+Screen /Custom help/
Sleep 1500ms
Enter
Wait+Screen /Question only/
Sleep 1500ms
Enter
Wait+Screen /Legacy/
Sleep 1500ms
Enter
Sleep 2s

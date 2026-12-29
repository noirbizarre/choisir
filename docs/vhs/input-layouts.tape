Output docs/assets/input-layouts.gif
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
Type "mise example input_layouts"
Enter
Wait+Screen /Auto without help/
Show
Sleep 1500ms
Enter
Wait+Screen /Auto with help/
Sleep 1500ms
Enter
Wait+Screen /Forced inline/
Sleep 1500ms
Enter
Wait+Screen /Forced below/
Sleep 1500ms
Enter
Wait+Screen /Hint display/
Sleep 1500ms
Enter
Wait+Screen /Legacy/
Sleep 1500ms
Enter
Sleep 2s

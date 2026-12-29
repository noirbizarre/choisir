Output docs/assets/item-shortcuts.gif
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
Type "mise example select_item_shortcuts"
Enter
Wait+Screen /Writable source/
Show
Sleep 1500ms
Type "a"
Wait+Screen /Read-only source/
Sleep 1500ms
Type "D"
Wait+Screen /Action: Diff/
Sleep 1500ms

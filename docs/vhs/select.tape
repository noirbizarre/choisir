Output docs/assets/select.gif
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
Type "mise example select_typeahead"
Enter
Wait+Screen /Destination/
Show
Sleep 1s
Type "pr"
Sleep 1s
Backspace
Sleep 700ms
Down
Sleep 700ms
Enter
Sleep 1500ms

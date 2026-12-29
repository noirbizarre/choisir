Output docs/assets/selection-reporting.gif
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
Type "mise example selection_reporting"
Enter
Wait+Screen /Repository/
Show
Sleep 1s
Down
Sleep 700ms
Enter
Wait+Screen /Checks/
Sleep 1s
Enter
Sleep 700ms
Type "lint"
Sleep 1s
Space
Sleep 700ms
Enter
Wait+Screen /Repository: personal; checks:/
Sleep 1500ms

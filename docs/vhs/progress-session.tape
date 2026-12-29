Output docs/assets/progress-session.gif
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
Type "mise example progress_session"
Enter
Wait+Screen /Preparing prompts/
Show
Wait+Screen /Project/
Sleep 1s
Down
Enter
Wait+Screen /Preparing name/
Wait+Screen /Name/
Sleep 1s
Enter
Wait+Screen /Preparing checks/
Wait+Screen /Checks/
Sleep 1s
Enter
Sleep 700ms
Space
Enter
Wait+Screen /Preparing confirmation/
Wait+Screen /Proceed/
Sleep 1s
Left
Enter
Wait+Screen /Project: beta; name:/
Sleep 1500ms

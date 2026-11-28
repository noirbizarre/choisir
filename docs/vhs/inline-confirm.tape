Output docs/assets/inline-confirm.gif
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
Type "clear"
Enter
Type "target/debug/examples/inline_confirm"
Enter
Wait+Screen /Are you sure/
Show
Sleep 1s
Left
Sleep 1s
Right
Sleep 1s
Enter
Sleep 1s
Hide
Type "target/debug/examples/inline_confirm"
Enter
Wait+Screen /choose/
Show
Sleep 1s
Type "Y"
Sleep 1500ms

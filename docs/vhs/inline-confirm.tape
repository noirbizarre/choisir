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
Type "source docs/vhs/setup.bash; clear"
Enter
Type "mise example inline_confirm"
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
Type "mise example inline_confirm"
Enter
Wait+Screen /choose/
Show
Sleep 1s
Type "Y"
Sleep 1500ms
Hide
Type "mise example confirm_layouts"
Enter
Wait+Screen /Inline without help/
Enter
Wait+Screen /Inline with help/
Enter
Wait+Screen /Below without help/
Show
Sleep 1500ms
Left
Sleep 700ms
Enter
Wait+Screen /Below with help/
Sleep 1500ms
Enter
Wait+Screen /Apply the selected configuration changes/
Sleep 2s
Enter
Wait+Screen /Below context/
Sleep 1500ms
Enter
Sleep 1500ms

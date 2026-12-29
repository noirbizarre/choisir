Output docs/assets/dialoguer-prompts.gif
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
Type "mise example dialoguer_prompts"
Enter
Wait+Screen /Service name/
Show
Sleep 1s
Type "worker"
Sleep 1s
Enter
Wait+Screen /Enable service/
Sleep 1500ms
Type "n"
Sleep 1500ms

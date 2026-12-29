Output docs/assets/cli-input.gif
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
Type@20ms `owner=$(choisir input --prompt "GitHub owner" --default noirbizarre)`
Enter
Wait+Screen /GitHub owner ›/
Show
Sleep 1500ms
Type "me"
Sleep 1500ms
Enter
Sleep 1s
Hide
Type@20ms `echo "Owner: $owner"`
Enter
Wait+Screen /Owner: me/
Show
Sleep 2s

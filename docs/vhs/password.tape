Output docs/assets/password.gif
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
Type `token=$(choisir password --prompt "API token")`
Enter
Wait+Screen /API token ›/
Show
Sleep 1s
Type "s3cret-token"
Sleep 700ms
Enter
Sleep 1s
Hide
Type `password=$(choisir password --prompt "New password" --confirm)`
Enter
Wait+Screen /New password ›/
Show
Sleep 1s
Type "hunter2"
Enter
Wait+Screen /Repeat password ›/
Sleep 1s
Type "hunter2"
Enter
Sleep 1500ms
Hide
Type@20ms `echo "Secrets received"`
Enter
Wait+Screen /(?m)^Secrets received/
Show
Sleep 1500ms

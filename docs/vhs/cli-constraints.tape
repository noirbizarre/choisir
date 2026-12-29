Output docs/assets/cli-constraints.gif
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
Type@20ms `services=$(choisir multi-select --prompt "Enable services" --min 2 --max 3 \`
Enter
Type@20ms `  --delimiter : 1:API 2:Worker 3:Scheduler 4:Metrics)`
Enter
Wait+Screen /Enter confirm/
Show
Sleep 1s
Enter
Sleep 1s
Space
Down
Space
Sleep 1s
Down
Space
Down
Space
Sleep 1500ms
Enter
Sleep 1s
Hide
Type@20ms `echo "Service IDs:" $services`
Enter
Wait+Screen /IDs: 1 2 3/
Show
Sleep 2s

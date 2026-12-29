Output docs/assets/cli-selected.gif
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
Type@20ms `services=$(choisir multi-select --prompt "Enable services" --search typeahead \`
Enter
Type@20ms `  --selected 1 --min 1 --max 2 --delimiter : \`
Enter
Type@20ms `  1:API 2:Worker 3:Scheduler 4:Metrics)`
Enter
Wait+Screen /Enter confirm/
Show
Sleep 1500ms
Type "met"
Sleep 1s
Space
Sleep 1s
Backspace 3
Sleep 1500ms
Enter
Sleep 1s
Hide
Type@20ms `echo "Service IDs:" $services`
Enter
Wait+Screen /IDs: 1 4/
Show
Sleep 2s

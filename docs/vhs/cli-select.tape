Output docs/assets/cli-select.gif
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
Type@20ms `city=$(choisir select --prompt Destination --search typeahead --delimiter : \`
Enter
Type@20ms `  1:Paris 2:Berlin 3:Porto 4:Prague)`
Enter
Wait+Screen /> Paris/
Show
Sleep 1s
Type "pr"
Sleep 1s
Backspace
Sleep 700ms
Down
Sleep 700ms
Enter
Sleep 1s
Hide
Type@20ms `echo "City ID: $city"`
Enter
Wait+Screen /City ID: \d/
Show
Sleep 2s

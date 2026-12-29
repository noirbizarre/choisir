Output docs/assets/cli-select-fuzzy.gif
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
Type@20ms `command=$(choisir select --prompt Command --search fuzzy --delimiter : \`
Enter
Type@20ms `  1:"git status" 2:"git switch" 3:"cargo test" 4:"cargo build")`
Enter
Wait+Screen /> git status/
Show
Sleep 1s
Type@250ms "cgt"
Sleep 2s
Enter
Sleep 1s
Hide
Type@20ms `echo "Command ID: $command"`
Enter
Wait+Screen /Command ID: 3/
Show
Sleep 2s

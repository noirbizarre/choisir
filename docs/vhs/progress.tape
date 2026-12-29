Output docs/assets/progress.gif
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
Type@20ms `for step in {1..20}; do`
Enter
Type@20ms `  sleep 0.2`
Enter
Type@20ms `  echo "+1 photo-$step.jpg"`
Enter
Type@20ms `done | choisir progress --title Resizing --total 20`
Enter
Show
Sleep 5s

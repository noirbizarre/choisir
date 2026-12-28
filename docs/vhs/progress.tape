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
Type "clear"
Enter
Type `for step in {1..20}; do sleep 0.2; echo "+1 photo-$step.jpg"; done | target/debug/choisir progress --title Resizing --total 20`
Hide
Enter
Show
Sleep 5s

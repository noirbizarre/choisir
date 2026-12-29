Output docs/assets/cli-no-summary.gif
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
Type@20ms `repository=$(choisir select --prompt Repository --no-summary work personal)`
Enter
Wait+Screen /> work/
Show
Sleep 1s
Down
Sleep 700ms
Enter
Sleep 1s
Hide
Type@20ms `checks=$(choisir multi-select --prompt Checks --no-summary --min 1 fmt clippy test)`
Enter
Wait+Screen /Enter confirm/
Show
Sleep 1s
Space
Down
Space
Sleep 1s
Enter
Sleep 1s
Hide
Type@20ms `echo "Repository: $repository; checks:" $checks`
Enter
Wait+Screen /checks: fmt clippy/
Show
Sleep 2s

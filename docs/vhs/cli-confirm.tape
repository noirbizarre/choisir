Output docs/assets/cli-confirm.gif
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
Type@20ms `choisir confirm "Are you sure?" --default no && echo "Confirmed"`
Enter
Wait+Screen /Are you sure\? ›/
Show
Sleep 1s
Left
Sleep 700ms
Right
Sleep 700ms
Left
Sleep 700ms
Enter
Sleep 1500ms
Hide
Type@20ms `choisir confirm "Deploy to production?" --default no || echo "Not deployed"`
Enter
Wait+Screen /Deploy to production\? ›/
Show
Sleep 1500ms
Enter
Sleep 1500ms
Hide
Type@20ms `choisir confirm "Add a workflow?" --below --help-text "Runs the tests on GitHub" \`
Enter
Type@20ms `  && echo "Added"`
Enter
Wait+Screen /(?m)^› /
Show
Sleep 1500ms
Type "y"
Sleep 2s

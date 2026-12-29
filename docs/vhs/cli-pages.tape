Output docs/assets/cli-pages.gif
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
Type@20ms `services=$(seq -f "Service %02g" 0 29 \`
Enter
Type@20ms `  | choisir multi-select --prompt Services --pages --counter footer)`
# The list fills the terminal, so display the command before running it.
Show
Sleep 2s
Enter
Wait+Screen /PgUp/
Sleep 1s
Space
Sleep 700ms
PageDown
Sleep 1s
Space
Sleep 700ms
PageDown
Sleep 1s
Space
Sleep 1s
Enter
Sleep 1s
Hide
Type@20ms `echo "$services"`
Enter
Wait+Screen /(?m)^Service 00/
Show
Sleep 2s

Output docs/assets/advanced-selection.gif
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
Type "mise example select_vim"
Enter
Wait+Screen /Vim navigation/
Show
Sleep 1s
Type "jj"
Sleep 700ms
Type "k"
Sleep 700ms
Enter
Wait+Screen /Search keeps j/
Type "j"
Sleep 1s
Enter
Wait+Screen /City: jaipur/
Sleep 700ms
Hide
Type "clear"
Enter
Type "mise example multi_select_pages"
Enter
Wait+Screen /PgUp/
Show
Sleep 1s
Space
PageDown
Sleep 1s
Space
Type "worker"
Sleep 1s
Space
Escape
Sleep 1s
Enter
Wait+Screen /Selected:/
Sleep 700ms
Hide
Type "clear"
Enter
Type "mise example select_search_fields"
Enter
Wait+Screen /Search labels or descriptions/
Show
Sleep 1s
Type "HTTP"
Sleep 1500ms
Enter
Wait+Screen /Service: 1/
Sleep 1500ms

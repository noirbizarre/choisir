Output docs/assets/cli-vim.gif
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
Type@20ms `service=$(choisir select --prompt "Vim navigation" --vim --delimiter : \`
Enter
Type@20ms `  api:API worker:Worker metrics:Metrics)`
Enter
Wait+Screen /> API/
Show
Sleep 1s
Type "jj"
Sleep 700ms
Type "k"
Sleep 700ms
Enter
Sleep 1s
Hide
Type@20ms `city=$(choisir select --prompt "Search keeps j/k" --vim --search typeahead \`
Enter
Type@20ms `  --delimiter : paris:Paris jaipur:Jaipur kyoto:Kyoto)`
Enter
Wait+Screen /> Paris/
Show
Sleep 1s
Type "j"
Sleep 1s
Enter
Sleep 1s
Hide
Type@20ms `echo "Service: $service; city: $city"`
Enter
Wait+Screen /Service: worker; city: jaipur/
Show
Sleep 2s

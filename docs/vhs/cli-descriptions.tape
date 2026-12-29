Output docs/assets/cli-descriptions.gif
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
Type@20ms `service=$(choisir select --prompt "Search labels or descriptions" \`
Enter
Type@20ms `  --search typeahead --search-in both --descriptions inline --delimiter : \`
Enter
Type@20ms `  1:API:"Public HTTP endpoint" \`
Enter
Type@20ms `  2:Worker:"Background job processing" \`
Enter
Type@20ms `  3:Cache:"Redis cache storage" \`
Enter
Type@20ms `  4:"HTTP logs":"HTTP request history")`
Enter
Wait+Screen /> API/
Show
Sleep 1500ms
Type "http"
Sleep 1500ms
Escape
Sleep 700ms
Type "redis"
Sleep 1500ms
Enter
Sleep 1s
Hide
Type@20ms `echo "Service ID: $service"`
Enter
Wait+Screen /Service ID: 3/
Show
Sleep 2s

# Loaded by every tape while recording is hidden. Run VHS from the repository root.

# Without this, an installed choisir would be recorded instead of this checkout's build.
PATH="$PWD/target/debug:$PATH"

# Runs the prebuilt example, because the real task would add Cargo's build output to the recording.
mise() { "target/debug/examples/$2"; }

# Bash would otherwise prefix continued lines with "> ", which looks like the marker of the active choice.
PS2=""

# Inherited color settings would otherwise change the recorded styles, or remove them.
unset NO_COLOR FORCE_COLOR CLICOLOR CLICOLOR_FORCE

#!/usr/bin/env bash
# Drive `conveyor --demo` in a detached tmux pane of a given size, send it keys, capture the screen.
# Usage: drive-demo.sh <binary> <width> <height> <config.toml> [tmux key ...]
# The last screen is in $OUT/screen.txt (OUT defaults to a fresh temporary directory, printed on the last line).
set -euo pipefail
binary="${1:?binary}"
case "$binary" in
  */*) binary="$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")" ;;
  *) binary="$(command -v "$binary")" || { echo "drive-demo.sh: $1 is not on PATH" >&2; exit 1; } ;;
esac
width="${2:?width}"
height="${3:?height}"
config="${4:?config file (an empty file is the default config)}"
shift 4
command -v tmux >/dev/null || { echo "drive-demo.sh needs tmux" >&2; exit 1; }
out="${OUT:-$(mktemp -d)}"
mkdir -p "$out/home"
rm -f "$out/exit" "$out/stderr" "$out/screen.txt"
socket="conveyor-drive-demo-$$"
t() { tmux -L "$socket" -f /dev/null "$@"; }
run="$(printf '%q ' env -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u CONVEYOR_LOG \
  "CONVEYOR_CONFIG=$config" "HOME=$out/home" "$binary" --demo)"
trap 't kill-server 2>/dev/null || true' EXIT
t new-session -d -s demo -x "$width" -y "$height" \
  "$run 2>$(printf '%q' "$out/stderr"); echo \$? >$(printf '%q' "$out/exit"); sleep 30"
sleep 1.2
early=
for key in "$@"; do
  [ -f "$out/exit" ] && early=1
  t send-keys -t demo "$key"
  sleep 0.25
done
sleep 0.5
t capture-pane -t demo -p >"$out/screen.txt"
if [ "$(cat "$out/exit" 2>/dev/null)" = 0 ]; then
  echo "quit${early:+ early}"
elif [ -f "$out/exit" ]; then
  echo "died: exit $(cat "$out/exit")"
  head -n 8 "$out/stderr"
else
  echo alive
fi
echo "$out"

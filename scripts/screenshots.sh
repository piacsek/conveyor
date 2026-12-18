#!/usr/bin/env bash
# Usage: scripts/screenshots.sh [--only <name>]... [out-dir]   (needs tmux, freeze, Google Chrome, cargo build --release)
set -euo pipefail

only=" "
while [ "$#" -gt 0 ] && [ "$1" = --only ]; do
  [ "$#" -ge 2 ] || { echo "screenshots: --only needs an image name" >&2; exit 1; }
  only="$only$2 "
  shift 2
done
out="${1:-docs}"
shot=" "
root="$(cd "$(dirname "$0")/.." && pwd)"
bin="$root/target/release/conveyor"
cargo build --release --manifest-path "$root/Cargo.toml"
mkdir -p "$out"
font=()
advance=0.602
for f in "$HOME/Library/Fonts/FiraCodeNerdFont-Regular.ttf" /usr/share/fonts/truetype/firacode/FiraCodeNerdFont-Regular.ttf; do
  [ -f "$f" ] && font=(--font.file "$f") && advance=0.61538 && break
done

sock="conveyor-shots-$$"
home="$(mktemp -d)"
trap 'tmux -L "$sock" kill-server 2>/dev/null || true; rm -rf "$home"' EXIT
t() { tmux -L "$sock" -f /dev/null "$@"; }

shot_window="$(t new-session -d -s main -x 160 -y 14 -c "$home" -P -F '#{window_id}')"
t set -g status off

cp "$(dirname "$0")/truecolor.py" "$home/truecolor.py"

chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
[ -x "$chrome" ] || chrome="$(command -v google-chrome || command -v chromium || true)"

render() {
  local name="$1"
  shift
  local svg="$home/$name.svg"
  [ -s "$home/$name.ansi" ] || { echo "empty capture for $name" >&2; exit 1; }
  if [ -z "$chrome" ]; then
    freeze "$home/$name.ansi" -o "$out/$name.png" --theme catppuccin-mocha \
      --font.size 14 --margin 0 "$@" </dev/null
    return
  fi
  freeze "$home/$name.ansi" -o "$svg" --theme catppuccin-mocha "${font[@]}" \
    --font.family "FiraCode Nerd Font" --font.size 14 --margin 0 "$@" </dev/null
  # FiraCode has no ✗ ⊘ ▸; Chrome's default fallback is wider and shifts the rest of the row, so
  # the borders jog. Menlo has them at (almost) the same advance, and DejaVu is its Linux twin.
  sed -i.bak 's/font-family="FiraCode Nerd Font"/font-family="FiraCode Nerd Font, Menlo, DejaVu Sans Mono, monospace"/' "$svg"
  python3 "$root/scripts/svg-cells.py" "$svg" "$advance"
  local w h
  w="$(grep -o 'width="[0-9.]*"' "$svg" | sed -n 1p | grep -o '[0-9]*' | sed -n 1p)"
  h="$(grep -o 'height="[0-9.]*"' "$svg" | sed -n 1p | grep -o '[0-9]*' | sed -n 1p)"
  "$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 \
    --window-size="$w,$h" --screenshot="$out/$name.png" "file://$svg" >/dev/null 2>&1
}

shoot() {
  local name="$1" width="$2" height="$3" keys="$4"
  [ "$only" = " " ] || [[ "$only" == *" $name "* ]] || return 0
  t resize-window -t "$shot_window" -x "$width" -y "$height"
  t respawn-pane -k -t "$shot_window" "env -u XDG_CONFIG_HOME -u CONVEYOR_CONFIG -u XDG_STATE_HOME -u XDG_CACHE_HOME -u CONVEYOR_LOG HOME='$home' TZ=UTC CONVEYOR_DEMO_NOW=2026-11-18T14:23:00Z '$bin' --demo"
  sleep 1.5
  local key
  set -f
  for key in $keys; do
    if [ "$key" = pause ]; then
      sleep 1
      continue
    fi
    t send-keys -t "$shot_window" "$key"
  done
  set +f
  [ -n "$keys" ] && sleep 0.5
  t capture-pane -e -p -t "$shot_window" | python3 "$home/truecolor.py" >"$home/$name.ansi"
  render "$name" --padding 20,64,20,20 --window
  shot="$shot$name "
  echo "wrote $out/$name.png"
}

mkdir -p "$home/.config/conveyor"
printf '[ui]\nicons = "nerd"\n' >"$home/.config/conveyor/config.toml"
shoot details 160 35 "j S w y k J d"
shoot help 160 26 "?"
shoot confirm 160 26 "jSm"
shoot infra 160 26 "l Tab"
shoot no-queue 160 26 "l 3"
shoot approve 160 26 "2 S"
shoot batch 160 26 "J J S"
shoot worker 160 26 "l l l Tab"
shoot queue-actions 160 26 "l j S"
shoot queue-failure 160 26 "l j S e y"
shoot k9s 160 26 "l l l S"
shoot sync 160 26 "l l l j S u"
shoot memory 160 30 "l l l j S g pause"
shoot cpu 160 30 "l l l j S g pause l pause"
shoot pods 160 30 "l l l j S g pause d"
shoot queue-health 160 34 "l H Right Right Right Right pause h h h h h"
shoot zen 160 26 "Z"
shoot zoom 160 30 "l l j z d"
shoot usage 160 35 "l l l j d pause"
rm "$home/.config/conveyor/config.toml"
shoot plain 160 26 "j S w y"
for name in $only; do
  [[ "$shot" == *" $name "* ]] || { echo "screenshots: no image named $name" >&2; exit 1; }
done

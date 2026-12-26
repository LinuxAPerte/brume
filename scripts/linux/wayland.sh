#!/bin/sh
# Drives Brume with a mouse and a keyboard in a Wayland compositor without a screen, and checks what it did:
#   scripts/linux/wayland.sh PROGRAM [PICTURES]
# Each line of the answer starts with "ok" or "FAILED", and one failure is enough for the exit code. With the folder PICTURES,
# keeps a picture after each step. SCALE=2 for a screen with small points.
# Needs sway, wtype, grim, dbus-run-session and Python. For an ordinary account: Brume does not start as root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
program=$(realpath "$1") pictures=${2:+$(realpath "$2")} scale=${SCALE:-1}
folder=$(mktemp -d)
compositor=
finish() {
    [ -z "$compositor" ] || { kill "$compositor" && wait "$compositor"; } 2> /dev/null || true
    rm -rf "${folder:?}"
}
trap finish EXIT
trap 'exit 130' INT TERM

# Nothing of the desktop of the user may answer in the place of this one.
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK DBUS_SESSION_BUS_ADDRESS
export HOME="$folder" XDG_RUNTIME_DIR="$folder/run"
mkdir -m 700 "$XDG_RUNTIME_DIR"
cat > "$folder/sway.conf" << END
output HEADLESS-1 resolution $((1280 * scale))x$((800 * scale)) position 0 0 scale $scale
default_border none
xwayland disable
END
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c "$folder/sway.conf" > "$folder/sway.log" 2>&1 &
compositor=$!
for _ in $(seq 60); do
    WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -type s -name 'wayland-*' -printf %f)
    [ -z "$WAYLAND_DISPLAY" ] || break
    sleep 0.25
done
[ -n "$WAYLAND_DISPLAY" ] || { cat "$folder/sway.log" >&2; exit 1; }
export WAYLAND_DISPLAY
python3 "$here/wayland.py" "$program" "$folder" "$scale" "$pictures"

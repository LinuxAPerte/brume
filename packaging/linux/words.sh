# How the scripts of Brume speak to the user. package.sh puts these lines in each of them.

case "${BRUME_LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" in fr*) FRENCH=1 ;; *) FRENCH= ;; esac
# Usage: say "text in French" "text in English"
say() { if [ -n "$FRENCH" ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }

# Shows a message in a window too, because Brume is often started without a terminal.
show() {
    # The user asked for the answer here.
    [ -z "${IS_CHECK:-}" ] || { printf '%s\n' "$1"; return; }
    printf '%s\n' "$1" >&2
    if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && [ ! -t 2 ]; then
        zenity --warning --no-markup --title=Brume --text="$1" 2>/dev/null ||
            kdialog --title Brume --sorry "$1" 2>/dev/null || xmessage "$1" 2>/dev/null
    fi
}
stop() { show "$(say "$1" "$2")"; exit 1; }

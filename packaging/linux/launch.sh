#!/bin/sh
# Starts the installed Brume, or says what this computer lacks.
set -u

VERSION='@VERSION@'
HERE=$(dirname "$(readlink -f "$0")")
PROGRAM=$HERE/brume
FOLDER=$HERE

@WORDS@

@CHECKS@

# The uninstaller has a window, and cannot open without its libraries: this does the same work without it. As it does,
# it only removes what the installer wrote.
uninstall() {
    list=$HERE/installed-files.txt
    [ -f "$list" ] || stop "Brume vient d'un paquet : enlevez-le avec l'outil de votre système." \
        "Brume comes from a package: remove it with the tool of your system."
    if ! ldd "$HERE/uninstall" 2>&1 | grep -q 'not found'; then exec "$HERE/uninstall" "$@"; fi
    data=${XDG_DATA_HOME:-$HOME/.local/share}
    desktop=$(xdg-user-dir DESKTOP 2>/dev/null)
    for entry in "$data/applications/brume.desktop" "${desktop:-$HOME/Desktop}/brume.desktop"; do
        # Only the entry of the installer has this action.
        ! grep -qsF -e ' --uninstall' "$entry" || rm -f "$entry"
    done
    { tr -d '\r' < "$list"; printf 'uninstall\ninstallation.txt\ninstalled-files.txt\n'; } | while read -r name; do
        case "/$name/" in *[!A-Za-z0-9/._-]* | *//* | */.*) continue ;; esac
        rm -f "$HERE/$name"
        case "$name" in */*) rmdir -p --ignore-fail-on-non-empty "$HERE/${name%/*}" 2> /dev/null ;; esac
    done
    rmdir "$HERE" 2> /dev/null
    say "Brume est enlevé. Vos réglages et vos favoris restent dans $data/Brume : supprimez ce dossier pour tout effacer." \
        "Brume is removed. Your settings and bookmarks stay in $data/Brume: delete this folder to erase everything."
}

check_computer
if [ "${1:-}" = --uninstall ]; then
    shift
    uninstall "$@"
else
    run "$@"
fi

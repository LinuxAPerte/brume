#!/bin/sh
# The installer of Brume for Linux. This text checks that the computer can show its window, unpacks it and starts it. The
# installer follows, see installer/src/package.rs. Nothing is downloaded and no password is asked.
set -u

VERSION='@VERSION@'
SUM='@SUM@'

@WORDS@

@CHECKS@

check_computer
cache=${XDG_CACHE_HOME:-$HOME/.cache}
mkdir -p "$cache" && folder=$(mktemp -d "$cache/brume-setup.XXXXXX") ||
    stop "Impossible d'écrire dans $cache." "Cannot write in $cache."
trap 'rm -rf "$folder"' EXIT
trap 'exit 1' HUP INT TERM
PROGRAM=$folder/brume-setup
tail -n +"$(($(grep -an '^__PROGRAM__$' "$0" | head -n 1 | cut -d: -f1) + 1))" "$0" | gzip -dc > "$PROGRAM" 2> /dev/null
[ "$(sha256sum "$PROGRAM" | cut -d' ' -f1)" = "$SUM" ] ||
    stop "Ce fichier est abîmé ou incomplet, ou le disque est plein. Rien n'a été installé. Faites de la place, ou téléchargez-le à nouveau." \
        "This file is damaged or incomplete, or the disk is full. Nothing was installed. Make some room, or download it again."
chmod 700 "$PROGRAM"
# The window of the installer and Brume need the same package.
check_libraries
"$PROGRAM" "$@"
exit
__PROGRAM__

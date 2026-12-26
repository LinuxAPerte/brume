#!/bin/sh
# Brume for Linux: checks this computer, unpacks the program that follows this text, and starts it.
# Everything stays in the folder of the user. Nothing is downloaded and no password is asked.
set -u

VERSION='@VERSION@'
SUM='@SUM@'
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
APP="$DATA/brume-app"
PROGRAM="$APP/$VERSION-$(printf %.12s "$SUM")/brume"
MENU="$DATA/applications/brume.desktop"
FOLDER=$APP
ICONS="$DATA/icons/hicolor"
SIZES="16 24 32 48 64 128 256"

@WORDS@

@SOURCE@

unpack() {
    # After a power cut, the file can have its name and nothing in it.
    [ -x "$PROGRAM" ] && [ -s "$PROGRAM" ] && return
    folder=$(dirname "$PROGRAM")
    # Brume may be started twice at the same time.
    part="$PROGRAM.part$$"
    mkdir -p "$folder" || stop "Impossible d'écrire dans $folder." "Cannot write in $folder."
    packed_program | gzip -dc > "$part" 2>/dev/null
    if [ "$(sha256sum "$part" | cut -d' ' -f1)" != "$SUM" ]; then
        rm -f "$part"
        stop "Ce fichier est abîmé ou incomplet, ou le disque est plein. Faites de la place, ou téléchargez-le à nouveau." \
            "This file is damaged or incomplete, or the disk is full. Make some room, or download it again."
    fi
    chmod 700 "$part" && sync "$part" && mv "$part" "$PROGRAM"
}

@CHECKS@

# The program `$1` in the line `Exec` of a menu: quoted, then escaped as every text of the file, then without codes.
# The desktop looks for the program before it reads the codes: with one in its path, `env` is the program.
menu_command() {
    case "$1" in *%*) printf 'env ' ;; esac
    printf '"%s"' "$(printf %s "$1" | sed -e 's/[\\"`$]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')"
}

install_menu() {
    # The graphical installer uses the same folder and the same entry.
    [ ! -e "$APP/installation.txt" ] || stop "Brume est déjà installé avec son installateur, et déjà dans le menu." \
        "Brume is already installed with its installer, and already in the menu."
    mkdir -p "$(dirname "$MENU")" "$APP" &&
        { [ "$SELF" -ef "$APP/brume.run" ] || cp "$SELF" "$APP/brume.run"; } && chmod 700 "$APP/brume.run" &&
        true > "$MENU" ||
        stop "Impossible d'ajouter Brume au menu." "Cannot add Brume to the menu."
    for size in $SIZES; do
        icon=$ICONS/${size}x$size/apps/brume.png
        mkdir -p "$(dirname "$icon")" && "$PROGRAM" --icon "$size" > "$icon" 2> /dev/null || rm -f "$icon"
    done
    cat > "$MENU" << END
[Desktop Entry]
Type=Application
Name=Brume
Comment=$(say "Navigateur web discret" "A discreet web browser")
Exec=$(menu_command "$APP/brume.run") %u
Icon=brume
Categories=Network;WebBrowser;
MimeType=x-scheme-handler/http;x-scheme-handler/https;
StartupWMClass=brume
END
    say "Brume est dans le menu des applications." "Brume is in the menu of the applications."
}

# What this file wrote, and nothing else.
uninstall() {
    left=
    for folder in "$APP"/[0-9]*-????????????; do
        # What a link leads to belongs to something else.
        [ -L "$folder" ] || rm -rf "$folder" || left=1
    done
    for size in $SIZES; do rm -f "$ICONS/${size}x$size/apps/brume.png" || left=1; done
    rm -f "$APP/brume.run" &&
        { ! grep -qsF brume.run "$MENU" || rm -f "$MENU"; } && [ -z "$left" ] ||
        stop "Tout n'a pas pu être enlevé." "Something could not be removed."
    rmdir "$APP" 2> /dev/null
    say "Brume est enlevé. Vos réglages et vos favoris restent dans $DATA/Brume : supprimez ce dossier pour tout effacer." \
        "Brume is removed. Your settings and bookmarks stay in $DATA/Brume: delete this folder to erase everything."
}

check_computer

case "${1:-}" in
--uninstall) uninstall ;;
--install)
    unpack
    check_libraries
    install_menu
    ;;
--help)
    say "Options : --install (ajoute Brume au menu), --uninstall, --software (sans carte graphique), --check, --allow-box, --report" \
        "Options: --install (adds Brume to the menu), --uninstall, --software (without the graphics card), --check, --allow-box, --report"
    ;;
*)
    unpack
    run "$@"
    ;;
esac
exit
__PROGRAM__

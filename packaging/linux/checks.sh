# What Brume needs from this computer. package.sh puts these lines in the scripts that start it. They give VERSION, PROGRAM, and
# FOLDER: where Brume is, for the rule of AppArmor.

check_computer() {
    [ "$(uname -m)" = x86_64 ] || stop "Brume a besoin d'un PC 64 bits (x86-64)." "Brume needs a 64-bit PC (x86-64)."
    [ "$(id -u)" != 0 ] || stop "Lancez Brume avec votre compte, pas en administrateur." "Start Brume with your account, not as root."
}

is_gentoo() { [ -d /var/db/pkg ] && command -v emerge > /dev/null; }
# The commands of Gentoo do not hold `sudo`, which is not always there.
ROOT=$(! is_gentoo || say ", en administrateur" ", as root")

# Gentoo already built the engine, which saves hours, but only gives it when the options are the same: `keyring`
# is the one that the profiles for desktops leave out.
emerge_command() { echo "emerge --ask --getbinpkg $*"; }
engine_options() {
    file=/etc/portage/package.use
    [ -d "$file" ] && file=$file/brume
    echo "echo 'net-libs/webkit-gtk:6 wayland gstreamer keyring' >> $file"
}

# The packages of the system that hold the engine.
packages() {
    names=$(. /etc/os-release 2>/dev/null && echo "${ID:-} ${ID_LIKE:-}")
    if is_gentoo; then
        engine_options
        emerge_command "--noreplace net-libs/webkit-gtk:6 sys-apps/bubblewrap sys-apps/xdg-dbus-proxy $CODECS"
        return
    fi
    case " $names " in
    *" debian "* | *" ubuntu "*) echo "sudo apt install libwebkitgtk-6.0-4 bubblewrap xdg-dbus-proxy" ;;
    *" fedora "* | *" rhel "*) echo "sudo dnf install webkitgtk6.0 bubblewrap xdg-dbus-proxy" ;;
    *" arch "*) echo "sudo pacman -Syu --needed webkitgtk-6.0 bubblewrap xdg-dbus-proxy" ;;
    *suse*) echo "sudo zypper install libwebkitgtk-6_0-4 bubblewrap xdg-dbus-proxy" ;;
    *) echo "webkitgtk 6.0, bubblewrap, xdg-dbus-proxy" ;;
    esac
}

missing_libraries() { ldd "$PROGRAM" 2>&1 | awk '/=> not found/ { printf " %s", $1 }'; }

check_libraries() {
    # Before anything else: with another C library, the program does not even say what is missing.
    ! ldd --version 2>&1 | grep -q musl ||
        stop "Ce système utilise la bibliothèque musl. Brume est fait pour la glibc et ne peut pas marcher ici." \
            "This system uses the musl library. Brume is made for glibc and cannot work here."
    missing=$(missing_libraries)
    case "$(ldd "$PROGRAM" 2>&1)" in
    *"GLIBC_"*"not found"*)
        stop "Ce système est trop ancien pour Brume (il faut la glibc 2.35 ou plus récente)." \
            "This system is too old for Brume (it needs glibc 2.35 or newer)."
        ;;
    *"symbol lookup"*) missing=libwebkitgtk ;;
    esac
    case "$missing" in
    *libwebkitgtk* | *libgtk-4*)
        stop "Il manque le moteur des pages, WebKitGTK. Pour l'installer, tapez dans un terminal$ROOT :
$(packages)" "The engine of the pages, WebKitGTK, is missing. To install it, type in a terminal$ROOT:
$(packages)"
        ;;
    ?*)
        stop "WebKitGTK est installé, mais il manque à votre système :$missing. Une mise à jour est peut-être restée en route.
$(repair)" "WebKitGTK is installed, but your system lacks:$missing. An update may have stopped on the way.
$(repair)"
        ;;
    esac
}

# The packages of Gentoo that hold the missing files, or those that still ask for a file that none holds.
broken_packages() {
    for library in $missing; do
        lists=$(grep -l "/${library} " /var/db/pkg/*/*/CONTENTS) ||
            lists=$(grep -l "[;,]${library}[;,]" /var/db/pkg/*/*/NEEDED.ELF.2)
        for list in $lists; do
            folder=${list%/*}
            name=$(echo "${folder#/var/db/pkg/}" | sed 's/-[0-9][0-9.]*[a-z]*\(_[a-z0-9_]*\)*\(-r[0-9]*\)*$//')
            echo "$name:$(cut -d/ -f1 "$folder/SLOT")"
        done
    done | sort -u | tr '\n' ' '
}

repair() {
    if is_gentoo; then
        broken=$(broken_packages)
        say "Tapez dans un terminal$ROOT :" "Type in a terminal$ROOT:"
        emerge_command "--oneshot ${broken:-net-libs/webkit-gtk:6}"
    else
        say "Installez le paquet qui contient ce fichier." "Install the package that holds this file."
    fi
}

# The user of Gentoo chooses how the engine is built.
check_options() {
    for folder in /var/db/pkg/net-libs/webkit-gtk-*; do
        case "$(cat "$folder/SLOT" 2>/dev/null)" in 6 | 6/*) options=" $(cat "$folder/USE") " ;; esac
    done
    [ -n "${options:-}" ] || return 0
    again=$(emerge_command "--changed-use net-libs/webkit-gtk:6")
    case "$options" in *" seccomp "*) ;; *)
        stop "WebKitGTK a été construit sans son bac à sable (option seccomp), et Brume refuse d'ouvrir une page sans cette protection.
Gentoo l'active d'office : enlevez ce qui la retire dans /etc/portage/profile, puis, en administrateur :
$again" "WebKitGTK was built without its sandbox (option seccomp), and Brume refuses to open a page without this protection.
Gentoo turns it on by itself: remove what takes it away in /etc/portage/profile, then, as root:
$again"
        ;;
    esac
    lost=
    [ -z "${WAYLAND_DISPLAY:-}" ] || case "$options" in *" wayland "*) ;; *) lost="wayland" ;; esac
    case "$options" in *" gstreamer "*) ;; *) lost="$lost gstreamer" ;; esac
    [ -n "$lost" ] || return 0
    text=$(say "WebKitGTK a été construit sans : $lost. (wayland : l'affichage ; gstreamer : le son et les vidéos)
Pour l'ajouter, en administrateur :" "WebKitGTK was built without: $lost. (wayland: the display; gstreamer: sound and videos)
To add it, as root:"
        engine_options
        echo "$again")
    # Without Wayland, Brume can still open through X.
    case "$lost" in wayland*) [ -n "${DISPLAY:-}" ] || stop "$text" "$text" ;; esac
    show "$text" &
}

# The packages of Gentoo that hold what the videos of the web need.
CODECS="media-libs/gst-plugins-good:1.0 media-plugins/gst-plugins-libav:1.0 media-plugins/gst-plugins-vpx:1.0 media-plugins/gst-plugins-pulse:1.0"

# Usage: need "what in French" "what in English" PACKAGE ELEMENT... One of the elements is enough.
need() {
    what=$(say "$1" "$2") package=$3
    shift 3
    for element in "$@"; do
        case "$known" in *":  $element: "*) return ;; esac
    done
    lost="$lost
- $what"
    case "$wanted" in *"$package"*) ;; *) wanted="$wanted $package" ;; esac
}

# Without them, a page that holds a video stops. Nothing is said when the tool that lists them is not there.
check_codecs() {
    known=$(gst-inspect-1.0 2>/dev/null) && [ -n "$known" ] || return 0
    lost= wanted=
    set -- $CODECS
    need "les vidéos MP4" "MP4 videos" "$1" qtdemux
    need "les vidéos WebM (YouTube)" "WebM videos (YouTube)" "$1" matroskademux
    need "l'image H.264" "H.264 pictures" "$2" avdec_h264 openh264dec vah264dec vaapih264dec v4l2h264dec
    need "le son AAC" "AAC sound" "$2" avdec_aac faad fdkaacdec
    need "l'image VP9 (YouTube)" "VP9 pictures (YouTube)" "$3" vp9dec avdec_vp9 vavp9dec vaapivp9dec v4l2vp9dec
    need "le son Opus (YouTube)" "Opus sound (YouTube)" media-plugins/gst-plugins-opus:1.0 opusdec avdec_opus
    need "la sortie du son" "the output of sound" "$1" autoaudiosink
    need "le son par PulseAudio ou PipeWire" "sound through PulseAudio or PipeWire" "$4" pulsesink pipewiresink
    [ -n "$lost" ] || return 0
    say "Il manque de quoi lire ceci, et une page qui en contient peut s'arrêter :$lost" \
        "The system cannot play this, and a page that holds some may stop:$lost"
    if is_gentoo; then
        say "Tapez dans un terminal$ROOT :" "Type in a terminal$ROOT:"
        emerge_command "--noreplace$wanted"
    else
        say "Ajoutez les greffons GStreamer « good » et « libav » de votre système." \
            "Add the GStreamer plugins \"good\" and \"libav\" of your system."
    fi
}

# The program tries the box itself, because the system may allow it and not this script.
box_works() { [ "$("$PROGRAM" --check-box 2>/dev/null)" = yes ]; }

# The engine closes the pages with the first one, and stops when the second one is not there.
check_box_tools() {
    for tool in bwrap xdg-dbus-proxy; do
        command -v $tool > /dev/null || stop "Il manque $tool, dont le moteur a besoin pour isoler les pages. Tapez dans un terminal$ROOT :
$(packages)" "$tool is missing. The engine needs it to isolate the pages. Type in a terminal$ROOT:
$(packages)"
    done
}

# Ubuntu 23.10 and later only let the programs that they know make such boxes. This command adds Brume to them.
rule_command() {
    # AppArmor reads several characters in its own way, and the command has quotes: "?" stands for any character. The file
    # without a package keeps its program one folder lower than the installer: one rule is good for both.
    path=$(printf %s "$FOLDER" | LC_ALL=C sed 's|[^A-Za-z0-9/._-]|?|g')/{,*/}brume
    rule="abi <abi/4.0>,\ninclude <tunables/global>\nprofile brume $path flags=(unconfined) {\n  userns,\n}\n"
    file=/etc/apparmor.d/brume
    printf '%s\n' "sudo sh -c 'printf \"$rule\" > $file && apparmor_parser -r $file'"
}

check_box() {
    box_works && return
    check_box_tools
    [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = 1 ] || check_kernel
    stop "Votre système interdit à Brume d'isoler les pages, et Brume refuse d'ouvrir une page sans cette protection.
Cette commande autorise le programme $PROGRAM à le faire. Un autre programme de votre compte pourrait se mettre à sa place pour en profiter. Tapez dans un terminal :
$(rule_command)
Pour l'enlever : sudo rm /etc/apparmor.d/brume, puis redémarrez." \
        "Your system does not let Brume isolate the pages, and Brume refuses to open a page without this protection.
This command lets the program $PROGRAM do it. Another program of your account could put itself in its place to use it. Type in a terminal:
$(rule_command)
To remove it: sudo rm /etc/apparmor.d/brume, then restart."
}

# A kernel made by the user may lack what bubblewrap needs.
check_kernel() {
    lost=
    for option in USER_NS PID_NS NET_NS IPC_NS UTS_NS; do
        zcat /proc/config.gz 2>/dev/null | grep -qx "CONFIG_$option=y" || lost="$lost CONFIG_$option"
    done
    [ "$(cat /proc/sys/user/max_user_namespaces 2>/dev/null)" != 0 ] || lost="$lost user.max_user_namespaces>0"
    [ "$(cat /proc/sys/kernel/unprivileged_userns_clone 2>/dev/null)" != 0 ] || lost="$lost kernel.unprivileged_userns_clone=1"
    stop "Le noyau de ce système ne laisse pas Brume isoler les pages, et Brume refuse d'ouvrir une page sans cette protection.
À vérifier dans le noyau :${lost:- les espaces de noms (namespaces) des utilisateurs}." \
        "The kernel of this system does not let Brume isolate the pages, and Brume refuses to open a page without this protection.
To check in the kernel:${lost:- the namespaces of the users}."
}

# Nothing personal: no name, no address, no path.
report() {
    echo "Brume $VERSION"
    (. /etc/os-release 2>/dev/null && echo "${PRETTY_NAME:-?}")
    echo "Linux $(uname -r) $(uname -m)"
    echo "${XDG_SESSION_TYPE:-?} / ${XDG_CURRENT_DESKTOP:-?}"
    # What the system says of a missing library holds the name of the account.
    engine=$("$PROGRAM" --engine 2>/dev/null | head -n 1)
    echo "${engine:-missing:$(missing_libraries)}"
    if box_works; then echo "box: yes"; else echo "box: no"; fi
    ! is_gentoo || grep -H . /var/db/pkg/net-libs/webkit-gtk-*/USE
    command -v gst-inspect-1.0 > /dev/null || echo "codecs: not checked"
    check_codecs
    (command -v glxinfo > /dev/null && glxinfo -B 2>/dev/null | grep -E 'OpenGL (renderer|version)') || true
}

# Starts the program with the options of the user, or answers the ones of this script.
run() {
    case "${1:-}" in
    --check | --allow-box)
        IS_CHECK=1
        check_libraries
        ! is_gentoo || check_options
        check_box
        say "Rien ne manque : Brume peut s'ouvrir." "Nothing is missing: Brume can open."
        return
        ;;
    --report)
        report
        return
        ;;
    --software)
        shift
        export BRUME_SOFTWARE=1
        ;;
    esac
    # A program that can make its box has all its libraries: nothing more to look for.
    box_works || {
        check_libraries
        check_box
    }
    ! is_gentoo || check_options
    # The list of the codecs can take a second: the window does not wait for it.
    {
        codecs=$(check_codecs)
        [ -z "$codecs" ] || show "$codecs"
    } &
    exec "$PROGRAM" "$@"
}

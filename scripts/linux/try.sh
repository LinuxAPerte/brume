#!/bin/sh
# Installs Brume in a container, opens it there with an ordinary account and looks at the screen:
#   scripts/linux/try.sh NAME IMAGE "commands that install it, with the packages in /dist"
#   scripts/linux/try.sh NAME IMAGE portable FILE
#   scripts/linux/try.sh NAME IMAGE installer FILE
# The last two are for a file that needs no package: it has to say what to type, and only that is typed.
# With OLD, the commands that install a former version, the first form is an update. With REMOVE, Brume is then uninstalled, and
# nothing of it may stay out of the folder of its user.
# Writes target/linux/tried/NAME.txt and NAME.png. Needs docker, Xvfb and Python on this computer.
set -eu
cd "$(dirname "$0")/../.."
name=$1 image=$2 install=$3 file=${4:-}
out=target/linux/tried
mkdir -p $out
box=brume-try-$name
as_root() { docker exec "$box" sh -ec "$1"; }
# A container cannot mount an AppImage: it unpacks itself instead.
as_someone() { docker exec --user someone --env DISPLAY --env APPIMAGE_EXTRACT_AND_RUN=1 "$box" "$@"; }

# Usage: install_alone COMMAND... The command says what is missing.
install_alone() {
    as_root "! command -v apt-get > /dev/null || apt-get update -q"
    if as_someone "$@" > $out/"$name"-answer.txt 2>&1; then
        echo "Nothing was missing in a system without anything"
        return 1
    fi
    cat $out/"$name"-answer.txt
    as_root "$(sed -n -e 's/^sudo //p' $out/"$name"-answer.txt | sed -e 's/^apt install/& -y/' -e 's/^dnf install/& -y/' \
        -e 's/^zypper/& -n/' -e 's/^pacman/& --noconfirm/')"
    as_someone "$@"
}
install() {
    case "$install" in
    portable)
        as_root "ln -s /dist/$file /usr/local/bin/brume"
        install_alone brume --check
        ;;
    installer)
        as_root "ln -s /home/someone/.local/share/brume-app/start.sh /usr/local/bin/brume"
        install_alone sh "/dist/$file" --quiet
        ;;
    *) { [ -z "${OLD:-}" ] || as_root "$OLD"; } && as_root "$install" ;;
    esac
}
remove() {
    as_root "command -v find" || { echo "Nothing is proved without the command find"; return 1; }
    as_root "$REMOVE"
    left=$(as_root "find / -xdev '(' -path /proc -o -path /sys -o -path /dist -o -path /home ')' -prune -o -iname '*brume*' -print") ||
        left="not known, the search failed"
    data=$(as_root "find /home/someone -iname brume -type d")
    echo "Left in the system: ${left:-nothing}. Data of the user: ${data:-LOST}"
    [ -z "$left" ] && [ -n "$data" ]
}

try() {
    # Brume makes its own boxes, which docker forbids by default. The page and the screen are on this computer.
    docker run --detach --rm --name "$box" --privileged --network host --ipc host \
        --volume /tmp/.X11-unix:/tmp/.X11-unix --volume "$PWD/target/linux/dist:/dist:ro" "$image" sleep 3000 > /dev/null
    # The screen and Brume share memory: like on a real desktop, they need the same account, or a screen of root. Not every
    # system comes with the tool that adds an account.
    number=$(id -u)
    [ "$number" != 0 ] || number=1234
    as_root "echo someone:x:$number:$number::/home/someone:/bin/sh >> /etc/passwd
        echo someone:x:$number: >> /etc/group
        mkdir -p /home/someone && chown $number:$number /home/someone"
    if ! install > $out/"$name"-install.txt 2>&1; then
        tail -n 40 $out/"$name"-install.txt
        echo "INSTALL FAILED"
        return 1
    fi
    as_someone brume --report || true
    as_someone brume --check || return 1
    system=$(as_root '. /etc/os-release && echo "$PRETTY_NAME"')
    SYSTEM=$system python3 scripts/linux/seen.py $out/"$name".png \
        docker exec --user someone --env DISPLAY --env APPIMAGE_EXTRACT_AND_RUN=1 "$box" sh -c 'exec $(command -v dbus-run-session) brume "$@"' brume || return 1
    if [ -n "${REMOVE:-}" ]; then
        remove > $out/"$name"-remove.txt 2>&1 || { echo "REMOVE FAILED"; tail -n 1 $out/"$name"-remove.txt; return 1; }
        tail -n 1 $out/"$name"-remove.txt
    fi
}

code=0
try > $out/"$name".txt 2>&1 || code=1
docker stop --time 1 "$box" > /dev/null 2>&1 || true
echo "$name: $([ $code = 0 ] && echo SEEN || echo FAILED) - $(tail -n 1 $out/"$name".txt)"
exit $code

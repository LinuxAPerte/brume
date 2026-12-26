#!/bin/bash
# What the Ubuntu machine of GitHub does: builds the program once, makes every package, then installs each one in its
# own system and looks at the screen. What it finds is in its log, as with the Windows machine: see common.ps1.
set -u
cd "$(dirname "$0")/../.." || exit 1
dist=target/linux/dist
mkdir -p results target/linux/tried $dist/old
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)}
step() { echo "STEP $1: $SECONDS s, exit $2"; }
# Usage: try NAME IMAGE INSTALL... See scripts/linux/try.sh.
try() {
    timeout "${LIMIT:-1300}" scripts/linux/try.sh "$@" > "results/$1.log" 2>&1
    local code=$?
    step "$1, $(tail -n 1 "results/$1.log"), $(df -h --output=avail / | tail -n 1) left" $code
}
# Usage: update SYSTEM NAME IMAGE. Installs the former package, then the new one, and uninstalls it at the end.
update() {
    local old="$1_OLD" remove="$1_REMOVE"
    OLD=${!old} REMOVE=${!remove} try "$2" "$3" "${!1}"
}
restrict() { sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns="$1"; }

# Each package is an update of this one, made from the same program.
old=0.1.9
new=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
# The words of README.md, from the folder of the file, without the questions.
DEBIAN='export DEBIAN_FRONTEND=noninteractive; cd /dist; apt install -y ./brume_'$new'_amd64.deb
dpkg --verify brume || true; dpkg-query -W brume | grep -F '$new
DEBIAN_OLD="export DEBIAN_FRONTEND=noninteractive; apt-get update -q
apt-get install -y --no-install-recommends /dist/old/*.deb dbus fonts-dejavu-core; dpkg-query -W brume | grep -F $old"
DEBIAN_REMOVE='apt purge -y brume'
# Nobody signed the package. The log says whether the plain command is enough.
FEDORA='cd /dist; dnf install -y ./brume-'$new'-1.x86_64.rpm || { echo "NEEDS --no-gpgchecks"; dnf install -y --no-gpgchecks /dist/*.rpm; }
rpm --verify brume || true; rpm -q brume | grep -F '$new
FEDORA_OLD="dnf install -y /dist/old/*.rpm || dnf install -y --no-gpgchecks /dist/old/*.rpm
dnf install -y /usr/bin/dbus-run-session dejavu-sans-fonts; rpm -q brume | grep -F $old"
FEDORA_REMOVE='dnf remove -y brume'
SUSE='cd /dist; zypper --non-interactive install --allow-unsigned-rpm ./brume-'$new'-1.x86_64.rpm
rpm --verify brume || true; rpm -q brume | grep -F '$new
SUSE_OLD="zypper --non-interactive install --allow-unsigned-rpm /dist/old/*.rpm
zypper --non-interactive install dejavu-fonts findutils
zypper --non-interactive install dbus-1-daemon dbus-1-tools || echo 'Brume will have no session bus'
rpm -q brume | grep -F $old"
SUSE_REMOVE='zypper --non-interactive remove brume'
# makepkg refuses to work for the administrator.
ARCH='cp /dist/arch/PKGBUILD /dist/*.tar.gz /home/maker; chown -R maker /home/maker
su maker -c "cd && rm *.pkg.tar.zst && makepkg -si --noconfirm && namcap PKGBUILD *.pkg.tar.zst"
pacman -Qkk brume-bin || true; pacman -Q brume-bin | grep -F '$new
ARCH_OLD='pacman -Syu --noconfirm --needed base-devel namcap ttf-dejavu
useradd -m maker; echo "maker ALL=(ALL) NOPASSWD: ALL" >> /etc/sudoers
cp /dist/old/arch/PKGBUILD /dist/old/*.tar.gz /home/maker; chown -R maker /home/maker
su maker -c "cd && makepkg -si --noconfirm"
pacman -Q brume-bin | grep -F '$old
ARCH_REMOVE='pacman -Rns --noconfirm brume-bin'
# The engine is only taken already built, and before the archive is there: it is the longest part. Some packages that are
# already built want 32-bit libraries, which emerge then has to allow.
GENTOO='export MAKEOPTS=-j4; emerge-webrsync -q; eselect profile set default/linux/amd64/23.0/desktop
mkdir -p /etc/portage/package.use /etc/portage/package.accept_keywords /etc/portage/repos.conf
echo "net-libs/webkit-gtk:6 wayland gstreamer keyring" > /etc/portage/package.use/brume
echo "www-client/brume-bin ~amd64" > /etc/portage/package.accept_keywords/brume
get="emerge --getbinpkg --update --newuse --autounmask=y --autounmask-continue=y"
needed="net-libs/webkit-gtk:6 sys-apps/bubblewrap sys-apps/xdg-dbus-proxy sys-apps/dbus media-fonts/dejavu
    media-libs/gst-plugins-good:1.0 media-plugins/gst-plugins-libav:1.0 media-plugins/gst-plugins-vpx:1.0 media-plugins/gst-plugins-pulse:1.0"
try() {
    "$@" --pretend --verbose $needed > /tmp/plan 2>&1; grep -v "^$" /tmp/plan | cut -c1-300 | tail -n 60
    grep -q "^.binary.*webkit-gtk" /tmp/plan && "$@" --quiet $needed
}
# The words of README.md, without the questions.
if try emerge --getbinpkg --noreplace --autounmask=y --autounmask-continue=y; then echo "PROVED: the command of the page"; else
    echo "NOT PROVED: the command of the page"; getuto; try $get || try $get --deep || try $get --deep --autounmask-use=y @world
fi
until [ -e /dist/SHA256SUMS ]; do sleep 5; done
local=/var/db/repos/local; mkdir -p $local/metadata $local/profiles
echo "masters = gentoo" > $local/metadata/layout.conf; echo local > $local/profiles/repo_name
printf "[local]\nlocation = $local\n" > /etc/portage/repos.conf/local.conf
cp -r /dist/gentoo/www-client $local; cp /dist/*.tar.gz /var/cache/distfiles
cd $local/www-client/brume-bin; ebuild *.ebuild manifest
emerge --getbinpkg --quiet www-client/brume-bin
useradd -m visitor; su visitor -c "cd /dist; sh brume-'$new'-linux.run --install" && ls /home/visitor/.local/share/applications ||
    echo "NOT PROVED: the file .run"'

# Each system takes 2 to 5 GB, and this machine keeps tools that nothing here uses.
sudo rm -rf /usr/share/dotnet /usr/local/lib/android /usr/local/.ghcup /opt/hostedtoolcache/CodeQL /usr/share/swift
df -h / /var/lib/docker
sudo apt-get update -q > /dev/null
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -q xvfb xdotool rpm lintian rpmlint desktop-file-utils appstream squashfs-tools \
    flatpak flatpak-builder dbus xdg-desktop-portal libwebkitgtk-6.0-4 bubblewrap xdg-dbus-proxy > results/tools.log 2>&1
step tools $?

# The systems come while the program is built.
LIMIT=2700 try gentoo gentoo/stage3:latest "$GENTOO" &
for image in ubuntu:22.04 debian:12 debian:13 kalilinux/kali-rolling linuxmintd/mint22-amd64 fedora:latest opensuse/tumbleweed archlinux:latest; do
    docker pull -q $image > /dev/null &
done
{
    flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo &&
        flatpak install --user -y --noninteractive flathub org.gnome.Platform//50 org.gnome.Sdk//50
} > results/flatpak-runtime.log 2>&1 &
runtime=$!

scripts/linux/program.sh > results/program.log 2>&1
step program $?
VERSION=$old DIST=$PWD/$dist/old scripts/linux/package.sh archive deb rpm arch > results/package-old.log 2>&1
step "package $old" $?
scripts/linux/package.sh archive deb rpm appimage run arch gentoo > results/package.log 2>&1
step package $?
scripts/linux/package.sh setup >> results/package.log 2>&1
step "installer made" $?
{
    lintian $dist/*.deb
    /usr/bin/python3 /usr/bin/rpmlint $dist/*.rpm
    desktop-file-validate packaging/linux/brume.desktop
    appstreamcli validate --no-net target/linux/tree/usr/share/metainfo/*.xml
} > results/linters.txt 2>&1

# This machine is an Ubuntu 24.04, where AppArmor can forbid the boxes: the package has to bring its rule, and the files
# without a package have to say what to type.
see() {
    python3 scripts/linux/seen.py "results/direct-$1.png" dbus-run-session "${@:2}"
    step "$1 with AppArmor" $?
}
# Usage: refused NAME COMMAND. Brume has to refuse, then to open once its command is typed.
refused() {
    "$2" --check && echo "NOT REFUSED"
    "$2" --check | grep '^sudo ' > rule.sh
    sh -ex rule.sh
    "$2" --check
    see "$1" "$2"
    sudo apparmor_parser -R /etc/apparmor.d/brume
    sudo rm /etc/apparmor.d/brume
}
direct() {
    for kind in x86_64.AppImage linux.run; do
        echo "== $kind"
        refused $kind "$(echo $dist/*-$kind)"
        rm -rf ~/.local/share/brume-app
    done
    echo "== installer"
    installed=~/.local/share/brume-app
    $dist/*-setup.run --quiet
    step "installer" $?
    refused installed $installed/start.sh
    $installed/start.sh --uninstall --quiet
    step "uninstaller" $?
    ls -R $installed ~/.local/share/applications
    echo "== package, beside a Brume without a package"
    portable=$(echo $dist/*-linux.run)
    "$portable" --check | grep '^sudo ' > rule.sh
    sh -ex rule.sh
    sudo apt-get install -y --no-install-recommends ./$dist/old/*.deb
    brume --check
    step "deb $old with AppArmor" $?
    sudo apt-get install -y --no-install-recommends ./$dist/*.deb
    cat /etc/apparmor.d/brume-package
    brume --check
    see deb brume
    sudo apt-get purge -y brume
    left=$(ls -d /etc/apparmor.d/brume-package /usr/lib/brume /usr/bin/brume; sudo aa-status | grep brume-package)
    echo "Left: ${left:-nothing}"
    [ -z "$left" ]
    step "nothing left of the deb" $?
    "$portable" --check
    step "the other rule is still there" $?
}
restrict 1
direct > results/direct.txt 2>&1
restrict 0
grep '^STEP' results/direct.txt

flatpak_trial() {
    wait $runtime
    tail -n 5 results/flatpak-runtime.log
    dbus-run-session scripts/linux/package.sh flatpak &&
        flatpak install --user -y --noninteractive $dist/*.flatpak &&
        flatpak info --user --show-permissions local.brume.Brume
    python3 scripts/linux/seen.py results/flatpak.png dbus-run-session flatpak run local.brume.Brume
}
{
    update DEBIAN debian-12 debian:12
    update DEBIAN debian-13 debian:13
    update DEBIAN kali kalilinux/kali-rolling
    update DEBIAN mint-22 linuxmintd/mint22-amd64
} &
{
    update FEDORA fedora fedora:latest
    update ARCH arch archlinux:latest
} &
{
    update SUSE opensuse opensuse/tumbleweed
    update DEBIAN ubuntu-22.04 ubuntu:22.04
} &
flatpak_trial > results/flatpak.txt 2>&1
step flatpak $?
try fedora-run fedora:latest portable "$(basename $dist/*-linux.run)"
try arch-run archlinux:latest portable "$(basename $dist/*-linux.run)"
try debian-setup debian:13 installer "$(basename $dist/*-setup.run)"
try fedora-setup fedora:latest installer "$(basename $dist/*-setup.run)"

try fedora-appimage fedora:latest portable "$(basename $dist/*.AppImage)"
# The machine stops after 55 minutes with nothing written: what is not over before is left.
while [ -n "$(jobs -r)" ] && [ $SECONDS -lt 3000 ]; do sleep 5; done
cp target/linux/tried/* results
cp $dist/SHA256SUMS results/SHA256SUMS.txt
ls -l $dist
for file in results/*; do
    if [ "$(stat -c %s "$file")" -gt 1500000 ]; then
        # The end of a long text is the part to read.
        tail -c 200000 "$file" > end.txt
        mv end.txt "$file"
    fi
    echo "FILE-BEGIN $(basename "$file")"
    base64 "$file"
    echo FILE-END
done

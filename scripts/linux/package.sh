#!/bin/sh
# Makes packages in target/linux/dist from target/linux/brume, the program that program.sh builds:
#   scripts/linux/package.sh [archive|deb|rpm|appimage|run|setup|arch|gentoo|flatpak]...
# "archive" comes first: the other ones take their files from it.
# With VERSION and DIST, makes them under another number and in another folder, to try an update.
set -eu
cd "$(dirname "$0")/../.."
umask 022
root=$PWD
from=packaging/linux
work=$root/target/linux
dist=${DIST:-$work/dist}
tree=$work/tree
program=$work/brume
version=${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
archive=brume-$version-linux-x86_64.tar.gz
# Two builds of the same sources give the same files.
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct 2> /dev/null || stat -c %Y Cargo.toml)
export SOURCE_DATE_EPOCH
ID=local.brume.Brume
# The official start program of the AppImage files.
RUNTIME=20251108
RUNTIME_SUM=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
# What the packages ask for. A new library of the program has to be added to each of them.
LIBRARIES="ld-linux-x86-64.so.2 libc.so.6 libfontconfig.so.1 libgcc_s.so.1 libgdk_pixbuf-2.0.so.0 libgio-2.0.so.0 libglib-2.0.so.0 \
libgobject-2.0.so.0 libgraphene-1.0.so.0 libgtk-4.so.1 libjavascriptcoregtk-6.0.so.1 libm.so.6 libsoup-3.0.so.0 libwebkitgtk-6.0.so.4"

fail() { echo "$1" >&2; exit 1; }

# Puts words.sh and checks.sh in a script, then the values of the packages.
assemble() {
    sed -e "/^@WORDS@\$/{r $from/words.sh
d}" -e "/^@CHECKS@\$/{r $from/checks.sh
d}" "$1" | fill
}
fill() {
    sed -e "s/@VERSION@/$version/g" -e "s/@DATE@/$(date -u -d "@$SOURCE_DATE_EPOCH" +%F)/g" -e "s/@ARCHIVE@/$archive/g" \
        -e "s/@SUM@/${sum:-}/g" -e "s/@SIZE@/${size:-}/g"
}

pack() { tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" -C "$1" -cf - "$2" | gzip -9n; }

check_program() {
    [ -x "$program" ] || fail "$program is missing: run scripts/linux/program.sh"
    for library in $(objdump -p "$program" | awk '$1 == "NEEDED" { print $2 }'); do
        case " $LIBRARIES " in *" $library "*) ;; *) fail "The packages do not know $library" ;; esac
    done
    newest=$(objdump -p "$program" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1)
    [ "$(printf 'GLIBC_2.35\n%s\n' "$newest" | sort -V | tail -n 1)" = GLIBC_2.35 ] ||
        fail "The program needs $newest: build it with scripts/linux/program.sh"
    ! grep -qaF -e "$HOME/" -e "$root" "$program" || fail "The program names a folder of this computer"
}

make_archive() {
    check_program
    rm -rf "$tree"
    mkdir -p "$tree/usr/bin" "$dist"
    install -Dm755 "$program" "$tree/usr/lib/brume/brume"
    assemble $from/launch.sh > "$tree/usr/lib/brume/launch.sh"
    chmod 755 "$tree/usr/lib/brume/launch.sh"
    ln -s ../lib/brume/launch.sh "$tree/usr/bin/brume"
    install -Dm644 $from/brume.desktop "$tree/usr/share/applications/brume.desktop"
    # Each small size has its own drawing: the desktop would make a blurred one of the large icon.
    for size in 16 24 32 48 64 128; do
        install -Dm644 assets/icons/$size.png "$tree/usr/share/icons/hicolor/${size}x$size/apps/brume.png"
    done
    install -Dm644 assets/brume.png "$tree/usr/share/icons/hicolor/256x256/apps/brume.png"
    install -Dm644 $from/apparmor "$tree/usr/share/brume/apparmor"
    mkdir -p "$tree/usr/share/metainfo" "$tree/usr/share/doc/brume/licenses"
    fill < $from/local.brume.Brume.metainfo.xml > "$tree/usr/share/metainfo/local.brume.Brume.metainfo.xml"
    cp LICENSE README.md README.fr.md "$tree/usr/share/doc/brume"
    cp licenses/*.txt "$tree/usr/share/doc/brume/licenses"
    python3 scripts/linux/licenses.py "$tree/usr/share/doc/brume/licenses/rust-crates.txt"
    chmod -R a+rX,go-w "$tree"
    pack "$tree" usr > "$dist/$archive"
}

make_deb() {
    folder=$work/deb
    rm -rf "$folder"
    mkdir -p "$folder/DEBIAN"
    cp -a "$tree/usr" "$folder"
    # Debian wants the licence under this name, and says where the long texts are.
    { echo "Brume is under the Mozilla Public License 2.0, whose text follows. The licences of its libraries and fonts"
        echo "are in /usr/share/doc/brume/licenses."
        echo
        echo "Copyright 2026 the authors of Brume"
        echo
        cat LICENSE; } > "$folder/usr/share/doc/brume/copyright"
    rm "$folder/usr/share/doc/brume/LICENSE"
    printf 'brume (%s) unstable; urgency=medium\n\n  * See README.md.\n\n -- Brume <brume@localhost>  %s\n' "$version" \
        "$(date -u -R -d "@$SOURCE_DATE_EPOCH")" | gzip -9n > "$folder/usr/share/doc/brume/changelog.gz"
    size=$(du -sk --apparent-size "$folder/usr" | cut -f1)
    fill < $from/debian/control > "$folder/DEBIAN/control"
    install -m755 $from/debian/postinst $from/debian/postrm "$folder/DEBIAN"
    (cd "$folder" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$folder/DEBIAN/md5sums"
    dpkg-deb --root-owner-group -Zxz --build "$folder" "$dist/brume_${version}_amd64.deb" > /dev/null
}

make_rpm() {
    folder=$work/rpm
    rm -rf "$folder"
    mkdir -p "$folder/SOURCES"
    cp "$dist/$archive" "$folder/SOURCES"
    fill < $from/rpm/brume.spec > "$folder/brume.spec"
    rpmbuild -bb --quiet --target x86_64 --define "_topdir $folder" --define 'use_source_date_epoch_as_buildtime 1' \
        --define '_buildhost localhost' "$folder/brume.spec"
    cp "$folder"/RPMS/x86_64/*.rpm "$dist"
}

# The start script of the files that the user downloads, with the shell function "$1" that gives the packed program, and
# the path of the downloaded file, "$2".
make_start() {
    sum=$(sha256sum "$program" | cut -d' ' -f1)
    assemble $from/start.sh | awk -v source="$1" -v self="$2" \
        '$0 == "@SOURCE@" { print "SELF=" self; print "packed_program() { " source "; }"; next } { print }'
}

make_run() {
    name=brume-$version-linux.run
    { make_start 'tail -n +"$(($(grep -an "^__PROGRAM__$" "$0" | head -n 1 | cut -d: -f1) + 1))" "$0"' '$0'
        gzip -9nc "$program"; } > "$dist/$name"
    chmod 755 "$dist/$name"
}

# The same files as in the archive, with the window that installs them.
make_setup() {
    folder=$work/setup
    rm -rf "$folder"
    mkdir -p "$folder"
    cp "$tree/usr/lib/brume/brume" assets/brume.png "$folder"
    cp "$tree/usr/lib/brume/launch.sh" "$folder/start.sh"
    cp -r "$tree/usr/share/doc/brume/." "$folder"
    name=brume-$version-linux-setup.run
    python3 scripts/linux/setup.py "$work/brume-setup.full" "$work/brume-setup" "$version" "$folder"
    sum=$(sha256sum "$work/brume-setup.full" | cut -d' ' -f1)
    { assemble $from/setup.sh
        gzip -9nc "$work/brume-setup.full"; } > "$dist/$name"
    chmod 755 "$dist/$name"
}

# The engine stays the one of the system: it is updated there, and its helpers only work at their own place.
make_appimage() {
    folder=$work/appimage
    rm -rf "$folder"
    mkdir -p "$folder"
    make_start 'cat "$(dirname "$(readlink -f "$0")")/brume.gz"' '${APPIMAGE:-$0}' | sed '/^__PROGRAM__$/d' > "$folder/AppRun"
    chmod 755 "$folder/AppRun"
    gzip -9nc "$program" > "$folder/brume.gz"
    cp "$tree/usr/share/applications/brume.desktop" assets/brume.png "$folder"
    ln -s brume.png "$folder/.DirIcon"
    cp -r "$tree/usr/share/doc/brume/." "$folder"
    cp $from/appimage-runtime.txt "$folder/licenses"
    runtime=$work/appimage-$RUNTIME
    if [ ! -f "$runtime" ]; then
        curl -sfL -o "$runtime.part" "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME/runtime-x86_64"
        echo "$RUNTIME_SUM  $runtime.part" | sha256sum --check --quiet || fail "The runtime of AppImage is another file"
        mv "$runtime.part" "$runtime"
    fi
    rm -f "$work/brume.squashfs"
    mksquashfs "$folder" "$work/brume.squashfs" -root-owned -noappend -quiet -no-progress -comp zstd
    cat "$runtime" "$work/brume.squashfs" > "$dist/brume-$version-x86_64.AppImage"
    chmod 755 "$dist/brume-$version-x86_64.AppImage"
}

# Arch and Gentoo build their package on the computer of the user, from the archive.
make_arch() {
    sum=$(sha256sum "$dist/$archive" | cut -d' ' -f1)
    mkdir -p "$dist/arch"
    fill < $from/arch/PKGBUILD > "$dist/arch/PKGBUILD"
}

make_gentoo() {
    mkdir -p "$dist/gentoo/www-client/brume-bin"
    fill < $from/gentoo/brume-bin.ebuild > "$dist/gentoo/www-client/brume-bin/brume-bin-$version.ebuild"
}

make_flatpak() {
    folder=$work/flatpak
    mkdir -p "$folder"
    cp "$dist/$archive" "$folder"
    fill < $from/flatpak/$ID.yml > "$folder/$ID.yml"
    (cd "$folder" && flatpak-builder --user --force-clean --disable-rofiles-fuse --repo=repo build $ID.yml)
    flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
        "$folder/repo" "$dist/brume-$version-x86_64.flatpak" $ID
}

[ $# -gt 0 ] || set -- archive deb rpm appimage run arch gentoo setup
for kind in "$@"; do
    make_"$kind"
done
cd "$dist"
# shellcheck disable=SC2035
sha256sum *.* | grep -v SHA256 > SHA256SUMS
cat SHA256SUMS

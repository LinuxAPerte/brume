# Copyright 2026 Brume
# Distributed under the terms of the Mozilla Public License 2.0

EAPI=8

inherit desktop xdg

DESCRIPTION="Discreet web browser"
HOMEPAGE="https://wiki.gentoo.org/wiki/No_homepage"
SRC_URI="@ARCHIVE@"
S="${WORKDIR}"

LICENSE="MPL-2.0"
SLOT="0"
KEYWORDS="-* ~amd64"
# The archive made by scripts/linux/package.sh goes in the folder of the downloads by hand.
RESTRICT="fetch mirror strip"

RDEPEND="
	>=dev-libs/glib-2.66:2
	gui-libs/gtk:4
	media-libs/fontconfig
	media-libs/graphene
	net-libs/libsoup:3.0
	x11-libs/gdk-pixbuf:2
	net-libs/webkit-gtk:6[seccomp,gstreamer]
	>=sys-libs/glibc-2.35
	app-misc/ca-certificates
	sys-apps/bubblewrap
	sys-apps/xdg-dbus-proxy
	media-libs/gst-plugins-good:1.0
	media-plugins/gst-plugins-libav:1.0
	media-plugins/gst-plugins-pulse:1.0
	media-plugins/gst-plugins-vpx:1.0
"

QA_PREBUILT="usr/lib/brume/brume"

pkg_nofetch() {
	einfo "Put ${A} in the folder DISTDIR of Portage."
}

src_install() {
	exeinto /usr/lib/brume
	doexe usr/lib/brume/brume usr/lib/brume/launch.sh
	dosym ../lib/brume/launch.sh /usr/bin/brume
	domenu usr/share/applications/brume.desktop
	local size
	for size in 16 24 32 48 64 128 256; do
		doicon -s ${size} usr/share/icons/hicolor/${size}x${size}/apps/brume.png
	done
	insinto /usr/share/metainfo
	doins usr/share/metainfo/local.brume.Brume.metainfo.xml
	dodoc -r usr/share/doc/brume/.
}

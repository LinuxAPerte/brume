# The program is already built: scripts/linux/package.sh gives its archive. The names of its libraries are the same in
# Fedora and openSUSE, so one package serves both.
Name:           brume
Version:        @VERSION@
Release:        1
Summary:        Discreet web browser
License:        MPL-2.0
Source0:        @ARCHIVE@
BuildArch:      x86_64
Requires:       bubblewrap
Requires:       ca-certificates
Requires:       xdg-dbus-proxy
Requires:       hicolor-icon-theme
%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none

%description
Brume blocks ads and trackers, asks before a page without encryption, and
forgets cookies and history when it closes. The tabs are on the side.
The pages are drawn by WebKitGTK, which the system keeps up to date.

%prep
%setup -q -c

%install
cp -a usr %{buildroot}
rm %{buildroot}/usr/share/brume/apparmor

%files
%doc /usr/share/doc/brume
/usr/bin/brume
/usr/lib/brume
/usr/share/applications/brume.desktop
/usr/share/icons/hicolor/*/apps/brume.png
/usr/share/metainfo/local.brume.Brume.metainfo.xml

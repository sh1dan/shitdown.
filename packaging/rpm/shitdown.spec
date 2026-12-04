Name:           shitdown
Version:        0.1.1
Release:        1
Summary:        Fast native Rust screenshot & annotation tool with upload to shitdown.cc
License:        AGPL-3.0-only
URL:            https://shitdown.cc

%description
capture. edit. share. — Fast native Rust screenshot & annotation software.

%install
mkdir -p %{buildroot}/usr/bin \
         %{buildroot}/usr/share/applications \
         %{buildroot}/etc/xdg/autostart \
         %{buildroot}/usr/share/icons/hicolor/scalable/apps \
         %{buildroot}/usr/share/icons/hicolor/256x256/apps \
         %{buildroot}/usr/share/metainfo
install -m 755 /tmp/work/dist/shitdown %{buildroot}/usr/bin/shitdown
install -m 644 /tmp/work/shitdown/packaging/debian/shitdown.desktop %{buildroot}/usr/share/applications/shitdown.desktop
install -m 644 /tmp/work/shitdown/packaging/debian/shitdown.desktop %{buildroot}/etc/xdg/autostart/shitdown.desktop
install -m 644 /tmp/work/shitdown/assets/favicon.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/shitdown.svg
install -m 644 /tmp/work/shitdown/assets/icon_256.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/shitdown.png
install -m 644 /tmp/work/shitdown/packaging/flatpak/cc.shitdown.app.appdata.xml %{buildroot}/usr/share/metainfo/cc.shitdown.app.appdata.xml

%files
/usr/bin/shitdown
/usr/share/applications/shitdown.desktop
/etc/xdg/autostart/shitdown.desktop
/usr/share/icons/hicolor/scalable/apps/shitdown.svg
/usr/share/icons/hicolor/256x256/apps/shitdown.png
/usr/share/metainfo/cc.shitdown.app.appdata.xml

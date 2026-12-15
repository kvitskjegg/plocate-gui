
#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

name="plocate-gui"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
arch="$(dpkg --print-architecture)"
root="$PWD"
out="$root/dist"
pkg="${name}_${version}_${arch}"

mkdir -p "$out"

echo "Building Plocate GUI $version..."
cargo build --release --locked

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

dest="$work/$pkg"

mkdir -p "$dest/DEBIAN"

# Application
install -Dm755 target/release/plocate-gui \
    "$dest/usr/bin/plocate-gui"

strip "$dest/usr/bin/plocate-gui"

# Desktop integration
install -Dm644 plocate-gui.desktop \
    "$dest/usr/share/applications/plocate-gui.desktop"

install -Dm644 plocate-gui.metainfo.xml \
    "$dest/usr/share/metainfo/plocate-gui.metainfo.xml"

install -Dm644 assets/plocate-gui.png \
    "$dest/usr/share/pixmaps/plocate-gui.png"

# Documentation
install -Dm644 LICENSE \
    "$dest/usr/share/doc/plocate-gui/copyright"

install -Dm644 README.md \
    "$dest/usr/share/doc/plocate-gui/README.md"

# Detect shared library dependencies
mkdir -p "$work/debian"

cat > "$work/debian/control" <<EOF
Source: plocate-gui
Section: utils
Priority: optional
Maintainer: Bjarte Kaldestad

Package: plocate-gui
Architecture: any
Description: Graphical frontend for plocate
EOF

libs="$(cd "$work" && \
    dpkg-shlibdeps -O -e"$dest/usr/bin/plocate-gui" \
    | sed -n 's/^shlibs:Depends=//p')"

size="$(du -sk "$dest" | cut -f1)"

# Package metadata
cat > "$dest/DEBIAN/control" <<EOF
Package: $name
Version: $version
Architecture: $arch
Maintainer: Bjarte Kaldestad
Section: utils
Priority: optional
Installed-Size: $size
Depends: ${libs:+$libs, }plocate, systemd, coreutils, xdg-utils, pkexec
Recommends: wl-clipboard, hicolor-icon-theme
Homepage: https://linuxdesktoptools.rf.gd
Description: Graphical frontend for plocate
 A lightweight graphical file search application
 built with Rust and Slint.
 .
 Search personal and system databases, manage search
 indexes and open files and folders directly.
 .
 Supports English, Norwegian Nynorsk and Norwegian Bokmal.
 .
 Part of the Linux Desktop Tools project.
EOF

# Build package
dpkg-deb --root-owner-group --build \
    "$dest" "$out/$pkg.deb"

echo
echo "========================================"
echo "DEB package successfully built"
echo "========================================"
echo "$out/$pkg.deb"

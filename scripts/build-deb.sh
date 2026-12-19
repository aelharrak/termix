#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

command -v dpkg-deb >/dev/null || {
    echo "dpkg-deb is required to build the Debian package." >&2
    exit 1
}

cargo build --release --manifest-path native/Cargo.toml

version="$(awk -F '"' '/^version =/ { print $2; exit }' native/Cargo.toml)"
architecture="$(dpkg --print-architecture)"
package_root="native/target/debian/termix"
output="native/target/debian/termix_${version}_${architecture}.deb"

rm -rf "$package_root"
install -D -m 0755 native/target/release/termix "$package_root/usr/bin/termix"
install -D -m 0644 native/icons/128x128.png "$package_root/usr/share/icons/hicolor/128x128/apps/termix.png"
install -D -m 0644 packaging/dev.termix.terminal.desktop "$package_root/usr/share/applications/dev.termix.terminal.desktop"
install -D -m 0644 packaging/dev.termix.terminal.metainfo.xml "$package_root/usr/share/metainfo/dev.termix.terminal.metainfo.xml"
install -D -m 0644 packaging/termix.1 "$package_root/usr/share/man/man1/termix.1"
gzip -9n "$package_root/usr/share/man/man1/termix.1"
install -D -m 0644 debian/copyright "$package_root/usr/share/doc/termix/copyright"
install -D -m 0644 debian/changelog "$package_root/usr/share/doc/termix/changelog"
gzip -9n "$package_root/usr/share/doc/termix/changelog"
install -D -m 0644 packaging/nautilus/termix-nautilus.py "$package_root/usr/share/nautilus-python/extensions/termix-nautilus.py"
install -D -m 0644 packaging/control "$package_root/DEBIAN/control"

sed -i -e "s/@VERSION@/$version/g" -e "s/@ARCHITECTURE@/$architecture/g" "$package_root/DEBIAN/control"
# The libraries the binary links against (libc, GTK, VTE, …) with the
# versions its symbols need, as dh_shlibdeps would compute them.
if command -v dpkg-shlibdeps >/dev/null; then
    depends="$(dpkg-shlibdeps -O -e "$package_root/usr/bin/termix" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
    if [[ -n "$depends" ]]; then
        sed -i "s|^Depends: .*|Depends: $depends|" "$package_root/DEBIAN/control"
    fi
fi
# Installed size and checksums, as dpkg and lintian expect.
installed_kib="$(du -sk --exclude=DEBIAN "$package_root" | cut -f1)"
echo "Installed-Size: $installed_kib" >>"$package_root/DEBIAN/control"
(cd "$package_root" && find usr -type f -exec md5sum {} + | sort -k2 >DEBIAN/md5sums)

dpkg-deb --root-owner-group --build "$package_root" "$output"
echo "Package created: $output"

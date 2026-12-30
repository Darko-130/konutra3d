#!/bin/sh
# Builds an AppImage. Usage: packaging/build-appimage.sh [x86_64|aarch64]
#
# Needs cargo-zigbuild and zig, for example from `pip install cargo-zigbuild
# ziglang`, and the Rust target: `rustup target add aarch64-unknown-linux-gnu`.
set -eu

arch=${1:-$(uname -m)}
case $arch in
    x86_64 | aarch64) ;;
    *) echo "unknown architecture: $arch" >&2; exit 1 ;;
esac
cd "$(dirname "$0")/.."

# An older glibc keeps the program running on older distributions.
glibc=2.31
triple=$arch-unknown-linux-gnu
cargo zigbuild --locked --release -p editor-app --target "$triple.$glibc"

work=target/appimage
dir=$work/$arch.AppDir
rm -rf "$dir"
install -Dm755 "target/$triple/release/konutra3d" "$dir/usr/bin/konutra3d"
install -Dm644 packaging/konutra3d.desktop "$dir/usr/share/applications/konutra3d.desktop"
install -Dm644 packaging/konutra3d.svg "$dir/usr/share/icons/hicolor/scalable/apps/konutra3d.svg"
licenses=$dir/usr/share/doc/konutra3d/licenses
python3 packaging/licenses.py "$triple" "$licenses"
cp LICENSE "$dir/usr/share/doc/konutra3d/"
cp assets/licenses/MakeHuman-CC0-1.0.md "$licenses/"
ln -s usr/bin/konutra3d "$dir/AppRun"
ln -s usr/share/applications/konutra3d.desktop "$dir/konutra3d.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/konutra3d.svg "$dir/konutra3d.svg"
ln -s konutra3d.svg "$dir/.DirIcon"

fetch() {
    [ -s "$work/$2" ] || {
        curl -fsSL --retry 3 -o "$work/$2.part" "https://github.com/AppImage/$1/$2"
        mv "$work/$2.part" "$work/$2"
    }
}
host=$(uname -m)
fetch appimagetool/releases/download/1.9.1 "appimagetool-$host.AppImage"
fetch type2-runtime/releases/download/continuous "runtime-$arch"
chmod +x "$work/appimagetool-$host.AppImage"

version=$(cargo metadata --locked --no-deps --format-version=1 |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["packages"][0]["version"])')
output=target/Konutra3D-$version-$arch.AppImage
# Also works where FUSE is missing, such as in containers.
ARCH=$arch APPIMAGE_EXTRACT_AND_RUN=1 "$work/appimagetool-$host.AppImage" \
    --runtime-file "$work/runtime-$arch" "$dir" "$output"
echo "$output"

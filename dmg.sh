#!/bin/sh
# Builds a disk image for people without Homebrew. The app is not notarized by Apple.
set -eu
cd "$(dirname "$0")"

if [ "$(uname -m)" != arm64 ]; then
    echo "The image is built only on and for Apple silicon." >&2
    exit 1
fi

version=$(/usr/bin/plutil -extract CFBundleShortVersionString raw Info.plist)
if ! grep -q "^version = \"$version\"$" Cargo.toml; then
    echo "Versions in Cargo.toml and Info.plist differ." >&2
    exit 1
fi

# Rust writes source paths into the program, and they contain the user name.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/build/maccofe"
cargo build --release --locked --target-dir target/dmg-build

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/image"
./bundle.sh "$work/image" target/dmg-build/release/maccofe
if grep -r -a -l -e "$HOME" -e "$PWD" -e "/Users/" -e "$(id -un)" "$work/image"; then
    echo "The files above contain local paths or the user name, the image was not built." >&2
    exit 1
fi
/usr/bin/codesign --verify --strict "$work/image/MacCofe.app"
ln -s /Applications "$work/image/Applications"

dmg=target/MacCofe-$version-apple-silicon.dmg
/usr/bin/hdiutil create -quiet -ov -volname MacCofe -srcfolder "$work/image" -format UDZO "$dmg"
/usr/bin/hdiutil verify -quiet "$dmg"
/usr/bin/shasum -a 256 "$dmg"

#!/bin/sh
# Assembles and signs MacCofe.app in the given folder from the release build.
set -eu
cd "$(dirname "$0")"

contents=$1/MacCofe.app/Contents
mkdir -p "$contents/MacOS" "$contents/Resources"
cp Info.plist "$contents/"
cp resources/MacCofe.icns "$contents/Resources/"
cp target/release/maccofe "$contents/MacOS/"
/usr/bin/codesign --force --sign - "$1/MacCofe.app"

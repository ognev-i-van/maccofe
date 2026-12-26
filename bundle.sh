#!/bin/sh
# Assembles and signs MacCofe.app: bundle.sh <folder> [program]
set -eu
cd "$(dirname "$0")"

contents=$1/MacCofe.app/Contents
mkdir -p "$contents/MacOS" "$contents/Resources"
cp Info.plist "$contents/"
cp resources/MacCofe.icns LICENSE THIRD-PARTY-LICENSES.txt "$contents/Resources/"
cp "${2-target/release/maccofe}" "$contents/MacOS/maccofe"
/usr/bin/codesign --force --sign - "$1/MacCofe.app"

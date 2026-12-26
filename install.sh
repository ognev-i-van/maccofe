#!/bin/sh
# Builds MacCofe, installs it to /Applications and lets the current user
# switch the sleep flag without a password.
set -eu
cd "$(dirname "$0")"

app=/Applications/MacCofe.app

if [ "$(id -u)" -eq 0 ]; then
    echo "Run without sudo: the permission is given to the current user." >&2
    exit 1
fi

bundle_id() { /usr/bin/plutil -extract CFBundleIdentifier raw "$1"; }

if [ -e "$app" ] && [ "$(bundle_id "$app/Contents/Info.plist")" != "$(bundle_id Info.plist)" ]; then
    echo "$app belongs to another program, nothing was changed." >&2
    exit 1
fi

cargo build --release --locked
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
./bundle.sh "$work"

./maccofe setup
./maccofe quit
rm -rf "$app"
/usr/bin/ditto "$work/MacCofe.app" "$app"
open "$app"
echo "Installed. Click the cup in the menu bar to turn it on."

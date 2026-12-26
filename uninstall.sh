#!/bin/sh
# Quits MacCofe, restores normal sleep and removes everything install.sh added.
set -eu
cd "$(dirname "$0")"

app=/Applications/MacCofe.app
bundle_id() { /usr/bin/plutil -extract CFBundleIdentifier raw "$1"; }

./maccofe remove
if [ -e "$app" ]; then
    if [ "$(bundle_id "$app/Contents/Info.plist")" = "$(bundle_id Info.plist)" ]; then
        rm -rf "$app"
    else
        echo "$app belongs to another program, left in place." >&2
    fi
fi
echo "Removed."

#!/bin/sh
# Builds MacCofe, installs it to /Applications and lets the current user
# switch the sleep flag without a password.
set -eu
cd "$(dirname "$0")"

app=/Applications/MacCofe.app
rule=/etc/sudoers.d/maccofe
pmset=/usr/bin/pmset

if [ "$(id -u)" -eq 0 ]; then
    echo "Run without sudo: the rule is written for the current user." >&2
    exit 1
fi

bundle_id() { /usr/bin/plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist"; }

if [ -e "$app" ] && [ "$(bundle_id "$app")" != "$(plutil -extract CFBundleIdentifier raw Info.plist)" ]; then
    echo "$app belongs to another program, nothing was changed." >&2
    exit 1
fi

cargo build --release --locked
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
built=$work/MacCofe.app
mkdir -p "$built/Contents/MacOS" "$built/Contents/Resources"
cp Info.plist "$built/Contents/"
cp resources/MacCofe.icns "$built/Contents/Resources/"
cp target/release/maccofe "$built/Contents/MacOS/"
codesign --force --sign - "$built"

echo "$(id -un) ALL=(root) NOPASSWD: $pmset -a disablesleep 0, $pmset -a disablesleep 1" >"$work/rule"
/usr/sbin/visudo -cf "$work/rule"
echo "Administrator password is needed to install $rule"
sudo /usr/bin/install -o root -g wheel -m 0440 "$work/rule" "$rule"

# The running copy clears the flag when it ends.
if pkill -U "$(id -u)" -f "^$app/Contents/MacOS/maccofe"; then sleep 2; fi
# Forget the password just entered, so that only the new rule can pass this check.
sudo -k
if ! sudo -n "$pmset" -a disablesleep 0; then
    echo "The rule in $rule does not work, the app was not installed." >&2
    exit 1
fi
rm -rf "$app"
/usr/bin/ditto "$built" "$app"
open "$app"
echo "Installed. Click the cup in the menu bar to turn it on."

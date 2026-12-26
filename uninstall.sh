#!/bin/sh
# Quits MacCofe, restores normal sleep and removes everything install.sh added.
set -eu
cd "$(dirname "$0")"

app=/Applications/MacCofe.app

if [ "$(id -u)" -eq 0 ]; then
    echo "Run without sudo." >&2
    exit 1
fi

if pkill -U "$(id -u)" -f "^$app/Contents/MacOS/maccofe"; then sleep 2; fi

# Stops here if the flag cannot be cleared: the rule is still needed then.
sudo /usr/bin/pmset -a disablesleep 0
sleep 1
if ! ioreg -r -c IOPMrootDomain -d 1 | grep -q '"SleepDisabled" = No'; then
    echo "The sleep flag is still set, nothing was removed." >&2
    exit 1
fi

sudo rm -f /etc/sudoers.d/maccofe
if [ -e "$app" ]; then
    if [ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = "$(plutil -extract CFBundleIdentifier raw Info.plist)" ]; then
        rm -rf "$app"
    else
        echo "$app belongs to another program, left in place." >&2
    fi
fi
rm -f "$HOME/Library/Logs/MacCofe.log"
echo "Removed. Normal sleep is restored."

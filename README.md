# MacCofe

A tiny macOS menu bar app that keeps your MacBook running with the lid closed, and turns itself off on low battery or overheating. The interface is in Russian.

## Install

Needs macOS 15 or later. Tested only on a MacBook Air M4 with macOS 27.

```sh
brew install ognev-i-van/tap/maccofe
maccofe setup
maccofe
```

Homebrew builds the app from source. `maccofe setup` asks for an administrator password once, to add `/etc/sudoers.d/maccofe`. That rule lets any program running under your user switch the system sleep flag (`pmset -a disablesleep 0` and `1`) without a password. It allows nothing else.

You can skip `maccofe setup`: the app asks for the same permission on the first click, in a standard macOS password window.

`maccofe` starts the app. After `brew upgrade`, restart it with `maccofe quit && maccofe`.

### From source

Needs Rust and the Xcode Command Line Tools. `./install.sh` builds the app, copies it to `/Applications`, adds the same rule and starts the app.

`./dmg.sh` builds a disk image in `target`, for Apple silicon only.

## Use

- **Click the cup** to turn the mode on or off. An orange steaming cup means the Mac will not sleep, an outlined cup means normal sleep.
- **Right-click or Ctrl-click** for the status, the battery charge, the reason of the last switch-off, and Quit.

The mode is always off after launch. While it is on, closing the lid turns the display off, external ones too, and everything else keeps running.

It turns itself off when:

- you open the lid;
- the charge drops below 10% without a charger;
- macOS reports critical heat;
- the sensors cannot be read for 10 seconds.

In the last three cases a Mac with a closed lid goes to sleep at once.

**Heat warning.** A running Mac in a closed bag gets hot. The app reacts only to the critical level reported by macOS. This cutoff has not been tested in a real bag yet, so keep an eye on the Mac.

The log is in `~/Library/Logs/MacCofe.log`.

## If the Mac does not sleep

The flag is cleared on quit and after a crash. If it cannot be cleared, the app stays open and shows the error in its menu. The flag can survive a sudden power loss or a kernel panic. Start MacCofe again, or clear it by hand:

```sh
sudo pmset -a disablesleep 0
```

## Uninstall

```sh
maccofe remove
brew uninstall maccofe
```

Keep this order: `maccofe remove` quits the app, restores normal sleep, and deletes the sudoers rule and the log. `brew uninstall` alone leaves the rule in place.

If you installed from source, run `./uninstall.sh` instead.

If you installed from a disk image, quit the app, move it to the Trash, and delete the permission:

```sh
sudo rm /etc/sudoers.d/maccofe
```

## License

[MIT](LICENSE)

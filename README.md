# MacCofe

A tiny macOS menu bar app that keeps your MacBook running with the lid closed, and turns itself off on low battery or overheating. The interface is in Russian.

## Install

Needs macOS 15 or later, Rust and the Xcode Command Line Tools. Tested only on a MacBook Air M4 with macOS 27.

```sh
./install.sh
```

The script builds the app, copies it to `/Applications` and asks for an administrator password once, to add `/etc/sudoers.d/maccofe`. That rule lets any program running under your user switch the system sleep flag (`pmset -a disablesleep 0` and `1`) without a password. It allows nothing else.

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

**Heat warning.** A running Mac in a closed bag gets hot. The app reacts only to the critical level reported by macOS, so keep an eye on it the first few times.

The log is in `~/Library/Logs/MacCofe.log`.

## If the Mac does not sleep

The flag is cleared on quit and after a crash. If it cannot be cleared, the app stays open and shows the error in its menu. The flag can survive a sudden power loss or a kernel panic. Start MacCofe again, or clear it by hand:

```sh
sudo pmset -a disablesleep 0
```

## Uninstall

```sh
./uninstall.sh
```

Quits the app, restores normal sleep, and removes the app, the sudoers rule and the log.

## License

[MIT](LICENSE)

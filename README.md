<img src="docs/screenshots/icon.png" width="128" align="right" alt="MacCofe icon: a cup of coffee on a closed laptop">

# MacCofe - keeps your agents working with the lid closed

[![Build Status](https://github.com/ognev-i-van/maccofe/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ognev-i-van/maccofe/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

`MacCofe` is a tiny macOS menu bar app that keeps a MacBook running with the lid closed. It is made for coding agents: give Claude Code, Codex or any other agent a long task, click the cup, close the laptop, and the agent keeps working. Builds, tests, containers and downloads keep running too.

Normally macOS puts a MacBook to sleep when the lid closes, and everything on it stops until you come back. `caffeinate` does not prevent that. MacCofe switches off system sleep itself, and takes care to switch it back on.

- **One click.** An orange steaming cup means the Mac will not sleep. An outlined cup means normal sleep.
- **Turns itself off when you open the lid.** You come back, and the Mac sleeps as usual again. There is nothing to remember.
- **Watches the battery and the heat.** On low charge or critical heat it turns off, and a Mac with a closed lid goes to sleep at once.
- **Cleans up after itself.** Normal sleep comes back when you quit the app, and also if it crashes or is killed.
- **Small.** One native program written in Rust, with no network access and no analytics.

| Cup | Meaning |
|:---:|---|
| <img src="docs/screenshots/cup-on.png" width="32" alt="Orange steaming cup"> | On: the Mac keeps running with the lid closed |
| <img src="docs/screenshots/cup-off.png" width="32" alt="Outlined cup"> | Off: normal sleep |

The interface is in Russian. The menu says "MacCofe is on: the Mac will not sleep with the lid closed", then the charge, then Quit:

<img src="docs/screenshots/menu.png" width="420" alt="MacCofe menu: status, battery charge, Quit">

## Install

Needs macOS 15 or later. Tested only on a MacBook Air M4 with macOS 27.

### Homebrew

```sh
brew install ognev-i-van/tap/maccofe
maccofe setup
maccofe
```

Homebrew builds the app from source. `maccofe setup` asks for an administrator password once, see [Permission](#permission). `maccofe` starts the app. After `brew upgrade`, restart it with `maccofe quit && maccofe`.

### Disk image

For Apple silicon only.

1. Download the `.dmg` file from the [latest release](https://github.com/ognev-i-van/maccofe/releases/latest).
2. Open it and drag MacCofe to Applications.
3. Open MacCofe. macOS blocks it, because the app is not notarized by Apple.
4. If you trust it, open System Settings > Privacy & Security, scroll down to Security, click Open Anyway and confirm. Apple describes this step [here](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac).
5. Click the cup. On the first click MacCofe asks for the [permission](#permission).

There are no automatic updates. To update, quit MacCofe and repeat these steps with the new image.

### From source

Needs Rust and the Xcode Command Line Tools.

```sh
git clone https://github.com/ognev-i-van/maccofe.git
cd maccofe
./install.sh
```

The script builds the app, copies it to `/Applications`, adds the permission and starts the app. `./dmg.sh` builds a disk image in `target` instead, for Apple silicon only.

## Use

1. Start your agent, build or download.
2. Click the cup. It turns orange.
3. Close the lid. The display goes off, external ones too, and everything else keeps running.
4. Open the lid. MacCofe turns itself off.

Right-click or Ctrl-click the cup for the status, the battery charge, the reason of the last switch-off, and Quit. The mode is always off after launch.

MacCofe turns itself off when:

| What happened | Mac with a closed lid |
|---|---|
| You open the lid | - |
| The charge drops below 10% without a charger | goes to sleep at once |
| macOS reports critical heat | goes to sleep at once |
| The sensors cannot be read for 10 seconds | goes to sleep at once |

> [!WARNING]
> A running Mac in a closed bag gets hot. The app reacts only to the critical level reported by macOS. This cutoff has not been tested in a real bag yet, so keep an eye on the Mac.

## How it works

- **The sleep flag.** A click runs `pmset -a disablesleep 1`, the system setting that stops all sleep, a closed lid included. The next click sets it back to `0`. The cup shows the real value read from the system, even if another program changed it.
- **Checks.** Every 2 seconds the app reads the lid, the charge, the heat and the flag, and turns the mode off if any rule above applies.
- **The watchdog.** A small separate process waits for the app to end. If the app crashes or is killed, the watchdog clears the flag, and puts the Mac to sleep if the lid is closed.
- **The log.** `~/Library/Logs/MacCofe.log` says when and why the mode went on and off. It stays on your Mac.

### Permission

Changing the sleep flag needs administrator rights. MacCofe adds one file, `/etc/sudoers.d/maccofe`, that lets any program running under your user run exactly two commands without a password: `pmset -a disablesleep 0` and `pmset -a disablesleep 1`. It allows nothing else.

`maccofe setup` and `./install.sh` add it from the terminal. Without them the app asks for it on the first click, with Touch ID or an administrator password. The system window names `authopen`, the macOS program that creates the file. MacCofe sees neither the fingerprint nor the password.

If the file is already there but does not work, macOS asks for the password only.

<details>
<summary>What the app shows before asking</summary>

"Allow MacCofe to control the sleep of this Mac?", what the permission gives, and the buttons Cancel and Allow:

<img src="docs/screenshots/permission.png" width="560" alt="Window that explains the permission">

</details>

## If the Mac does not sleep

If the flag cannot be cleared, the app stays open and shows the error in its menu. The flag can survive a sudden power loss or a kernel panic. Start MacCofe again, or clear it by hand:

```sh
sudo pmset -a disablesleep 0
```

## Uninstall

Homebrew:

```sh
maccofe remove
brew uninstall maccofe
```

Keep this order: `maccofe remove` quits the app, restores normal sleep, and deletes the permission and the log. `brew uninstall` alone leaves the permission in place.

From source: run `./uninstall.sh`.

From a disk image: quit the app, move it to the Trash, then delete the permission and the log:

```sh
sudo rm /etc/sudoers.d/maccofe
rm ~/Library/Logs/MacCofe.log
```

## Development

```sh
cargo test
cargo build --release
```

The rules that decide when to turn off are in `src/policy.rs`, apart from the system calls, and unit tests cover all of them. The menu bar, the lid and the sensors are checked by hand on a real MacBook. GitHub Actions runs the tests and builds the app on every push to `main` and on every pull request.

## Attribution

- [objc2](https://github.com/madsmtm/objc2) by Mads Marquart gives Rust access to the macOS frameworks (MIT; some of its crates are also available under Zlib or Apache-2.0).
- [bitflags](https://github.com/bitflags/bitflags) and [libc](https://github.com/rust-lang/libc) by the Rust project (MIT or Apache-2.0).
- The cups in the menu bar are [SF Symbols](https://developer.apple.com/sf-symbols/) by Apple, drawn by macOS and not covered by the license of this project. The app icon is original, see `resources/generate-icon.swift`.

The full notices are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt), which is also included in the app.

MacCofe is not affiliated with Apple.

## License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for more information.

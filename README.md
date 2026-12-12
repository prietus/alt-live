# ALT Live

![ALT Live configurator window](docs/screenshot.png)

**Live** key remapping and per-key colour for the Drop ALT (v1), with no
reflashing on every change. There are two parts:

- **Firmware** (`firmware/keymaps/live/`): a QMK keymap with VIA enabled and a
  custom channel for painting each LED individually.
- **App** (`src/`): a desktop configurator in Rust (egui) that talks to the
  keyboard over raw HID. Runs on Linux and macOS.

## 1. Firmware

The keymap builds on top of [qmk_firmware](https://github.com/qmk/qmk_firmware);
it is tested against commit `1355eb49`.

```sh
git clone --recurse-submodules https://github.com/qmk/qmk_firmware
git -C qmk_firmware checkout 1355eb49 && git -C qmk_firmware submodule update --init --recursive
cp -r firmware/keymaps/live qmk_firmware/keyboards/massdrop/alt/keymaps/
cd qmk_firmware && qmk compile -kb massdrop/alt -km live
```

This produces `massdrop_alt_live.bin`. Flash it with
[mdloader](https://github.com/Massdrop/mdloader) while the keyboard is in
bootloader mode (reset button on the underside, or hold `Fn`+`B` for half a
second):

```sh
mdloader --first --download massdrop_alt_live.bin --restart
```

Before flashing for the first time, save a copy of the original firmware so
you can go back.

## 2. App on Linux

You need Rust (`cargo`). The script builds and installs everything:

```sh
./linux/install.sh
```

It installs:

| What | Where |
|---|---|
| Binary | `~/.local/bin/alt-live` |
| `.desktop` launcher | `~/.local/share/applications/alt-live.desktop` |
| udev rule | `/etc/udev/rules.d/50-alt-live.rules` (asks for `sudo`) |

The udev rule gives the logged-in user access to the keyboard's raw HID
interface (`04d8:eed3`); without it the app cannot open the device.

### Arch Linux

There is a `-git` PKGBUILD that installs the same three pieces system-wide
(`/usr/bin`, `/usr/share/applications`, `/usr/lib/udev/rules.d`):

```sh
cd linux && makepkg -si
```

Replug the keyboard after installing so the udev rule applies.

### Checking the connection

To check the connection from a terminal, without opening a window:

```sh
alt-live --probe
```

## 3. App on macOS

```sh
cargo build --release
```

To get an application bundle, create `ALT Live.app/Contents/MacOS/`, copy
`target/release/alt-live` into it and put `macos/Info.plist` in
`ALT Live.app/Contents/`.

## Profile

The app stores its profile in `alt-live/profile.json` inside the user's config
directory (`~/.config` on Linux, `~/Library/Application Support` on macOS) and
sends the colours to the keyboard again every time it connects.

## License

GPL-3.0-or-later; see [LICENSE](LICENSE). The keymap derives from QMK's `via`
keymap, whose files are GPL-2.0-or-later, which allows distributing them under
version 3.

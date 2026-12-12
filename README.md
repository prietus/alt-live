# ALT Live

Remapeo de teclas y color por tecla **en vivo** para el Drop ALT (v1), sin
reflashear en cada cambio. Son dos piezas:

- **Firmware** (`firmware/keymaps/live/`): un keymap de QMK con VIA activado y
  un canal propio para pintar cada LED por separado.
- **App** (`src/`): un configurador de escritorio en Rust (egui) que habla con
  el teclado por raw HID. Funciona en Linux y macOS.

## 1. Firmware

El keymap se compila sobre [qmk_firmware](https://github.com/qmk/qmk_firmware);
está probado con el commit `1355eb49`.

```sh
git clone --recurse-submodules https://github.com/qmk/qmk_firmware
git -C qmk_firmware checkout 1355eb49 && git -C qmk_firmware submodule update --init --recursive
cp -r firmware/keymaps/live qmk_firmware/keyboards/massdrop/alt/keymaps/
cd qmk_firmware && qmk compile -kb massdrop/alt -km live
```

Sale `massdrop_alt_live.bin`. Se flashea con
[mdloader](https://github.com/Massdrop/mdloader), con el teclado en modo
bootloader (botón de reset de la base, o mantener `Fn`+`B` medio segundo):

```sh
mdloader --first --download massdrop_alt_live.bin --restart
```

Antes de flashear por primera vez conviene guardar una copia del firmware
original para poder volver atrás.

## 2. App en Linux

Hace falta Rust (`cargo`). El script compila e instala todo:

```sh
./linux/install.sh
```

Instala:

| Qué | Dónde |
|---|---|
| Binario | `~/.local/bin/alt-live` |
| Lanzador `.desktop` | `~/.local/share/applications/alt-live.desktop` |
| Regla udev | `/etc/udev/rules.d/50-alt-live.rules` (pide `sudo`) |

La regla udev da acceso al interfaz raw HID del teclado (`04d8:eed3`) al
usuario con la sesión iniciada; sin ella la app no puede abrir el dispositivo.

Para comprobar la conexión desde la terminal, sin abrir ventana:

```sh
alt-live --probe
```

## 3. App en macOS

```sh
cargo build --release
```

Para tenerla como aplicación, crea `ALT Live.app/Contents/MacOS/`, copia ahí
`target/release/alt-live` y pon `macos/Info.plist` en `ALT Live.app/Contents/`.

## Perfil

La app guarda el perfil en `alt-live/profile.json` dentro del directorio de
configuración del usuario (`~/.config` en Linux, `~/Library/Application Support`
en macOS) y vuelve a enviar los colores al teclado cada vez que conecta.

## Licencia

El keymap deriva del keymap `via` de QMK y mantiene su licencia, GPL-2.0-or-later.

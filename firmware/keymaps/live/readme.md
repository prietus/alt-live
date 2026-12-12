# `live` keymap for the Drop ALT (v1)

The stock VIA keymap for `massdrop/alt` plus a per-key colour overlay that the
ALT Live app drives over raw HID, through VIA's custom channel (channel 0).

Packet: `[ command, channel, value_id, payload... ]`

| Command | Value | Payload | Effect |
|---|---|---|---|
| set | 1 | `n`, then `n` × (`led`, `r`, `g`, `b`) | paint up to 7 LEDs |
| set | 2 | `led` or `0xFF` | clear one LED / all LEDs |
| set | 3 | `start`, `count`, `r`, `g`, `b` | paint a range |
| set | 4 | `0` or `1` | overlay off / on |
| get | 5 | | → `led_count`, `enabled`, `version` |
| get | 6 | `start` | → `n`, then `n` × (`is_set`, `r`, `g`, `b`) |

LEDs 0-66 are the keys, 67-104 the underglow ring. The overlay lives in RAM;
the app sends it again every time it connects.

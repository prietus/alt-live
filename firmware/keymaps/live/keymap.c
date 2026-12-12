/* Copyright 2021 Asdfire (@asdfire1)
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 2 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

#include QMK_KEYBOARD_H

enum alt_keycodes {
    U_T_AUTO = QK_KB_0,  //USB Extra Port Toggle Auto Detect / Always Active
    U_T_AGCR,              //USB Toggle Automatic GCR control
    DBG_TOG,               //DEBUG Toggle On / Off
    DBG_MTRX,              //DEBUG Toggle Matrix Prints
    DBG_KBD,               //DEBUG Toggle Keyboard Prints
    DBG_MOU,               //DEBUG Toggle Mouse Prints
    MD_BOOT,               //Restart into bootloader after hold timeout
};

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [0] = LAYOUT_65_ansi_blocker(
        KC_ESC,  KC_1,    KC_2,    KC_3,    KC_4,    KC_5,    KC_6,    KC_7,    KC_8,    KC_9,    KC_0,    KC_MINS, KC_EQL,  KC_BSPC, KC_DEL,
        KC_TAB,  KC_Q,    KC_W,    KC_E,    KC_R,    KC_T,    KC_Y,    KC_U,    KC_I,    KC_O,    KC_P,    KC_LBRC, KC_RBRC, KC_BSLS, KC_HOME,
        KC_CAPS, KC_A,    KC_S,    KC_D,    KC_F,    KC_G,    KC_H,    KC_J,    KC_K,    KC_L,    KC_SCLN, KC_QUOT,          KC_ENT,  KC_PGUP,
        KC_LSFT, KC_Z,    KC_X,    KC_C,    KC_V,    KC_B,    KC_N,    KC_M,    KC_COMM, KC_DOT,  KC_SLSH, KC_RSFT,          KC_UP,   KC_PGDN,
        KC_LCTL, KC_LGUI, KC_LALT,                            KC_SPC,                             KC_RALT, MO(1),   KC_LEFT, KC_DOWN, KC_RGHT
    ),
    [1] = LAYOUT_65_ansi_blocker(
        KC_GRV,  KC_F1,   KC_F2,   KC_F3,   KC_F4,   KC_F5,   KC_F6,   KC_F7,   KC_F8,   KC_F9,   KC_F10,  KC_F11,  KC_F12,  _______, KC_MUTE,
        _______, RGB_SPD, RGB_VAI, RGB_SPI, RGB_HUI, RGB_SAI, _______, U_T_AUTO,U_T_AGCR,_______, KC_PSCR, KC_SCRL, KC_PAUS, _______, KC_END,
        _______, RGB_RMOD,RGB_VAD, RGB_MOD, RGB_HUD, RGB_SAD, _______, _______, _______, _______, _______, _______,          _______, KC_VOLU,
        _______, RGB_TOG, _______, _______, _______, MD_BOOT, NK_TOGG, DBG_TOG, _______, _______, _______, _______,          KC_PGUP, KC_VOLD,
        _______, _______, _______,                            _______,                            _______, _______, KC_HOME, KC_PGDN, KC_END
    ),
    [2] = LAYOUT_65_ansi_blocker(
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,          _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,          _______, _______,
        _______, _______, _______,                            _______,                            _______, _______, _______, _______, _______
    ),
    [3] = LAYOUT_65_ansi_blocker(
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,          _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,          _______, _______,
        _______, _______, _______,                            _______,                            _______, _______, _______, _______, _______
    ),
};

#define MODS_SHIFT  (get_mods() & MOD_BIT(KC_LSFT) || get_mods() & MOD_BIT(KC_RSFT))
#define MODS_CTRL  (get_mods() & MOD_BIT(KC_LCTL) || get_mods() & MOD_BIT(KC_RCTL))
#define MODS_ALT  (get_mods() & MOD_BIT(KC_LALT) || get_mods() & MOD_BIT(KC_RALT))

bool process_record_user(uint16_t keycode, keyrecord_t *record) {
    static uint32_t key_timer;

    switch (keycode) {
        case U_T_AUTO:
            if (record->event.pressed && MODS_SHIFT && MODS_CTRL) {
                TOGGLE_FLAG_AND_PRINT(usb_extra_manual, "USB extra port manual mode");
            }
            return false;
        case U_T_AGCR:
            if (record->event.pressed && MODS_SHIFT && MODS_CTRL) {
                TOGGLE_FLAG_AND_PRINT(usb_gcr_auto, "USB GCR auto mode");
            }
            return false;
        case DBG_TOG:
            if (record->event.pressed) {
                TOGGLE_FLAG_AND_PRINT(debug_enable, "Debug mode");
            }
            return false;
        case DBG_MTRX:
            if (record->event.pressed) {
                TOGGLE_FLAG_AND_PRINT(debug_matrix, "Debug matrix");
            }
            return false;
        case DBG_KBD:
            if (record->event.pressed) {
                TOGGLE_FLAG_AND_PRINT(debug_keyboard, "Debug keyboard");
            }
            return false;
        case DBG_MOU:
            if (record->event.pressed) {
                TOGGLE_FLAG_AND_PRINT(debug_mouse, "Debug mouse");
            }
            return false;
        case MD_BOOT:
            if (record->event.pressed) {
                key_timer = timer_read32();
            } else {
                if (timer_elapsed32(key_timer) >= 500) {
                    reset_keyboard();
                }
            }
            return false;
        case RGB_TOG:
            if (record->event.pressed) {
              switch (rgb_matrix_get_flags()) {
                case LED_FLAG_ALL: {
                    rgb_matrix_set_flags(LED_FLAG_KEYLIGHT | LED_FLAG_MODIFIER | LED_FLAG_INDICATOR);
                    rgb_matrix_set_color_all(0, 0, 0);
                  }
                  break;
                case (LED_FLAG_KEYLIGHT | LED_FLAG_MODIFIER | LED_FLAG_INDICATOR): {
                    rgb_matrix_set_flags(LED_FLAG_UNDERGLOW);
                    rgb_matrix_set_color_all(0, 0, 0);
                  }
                  break;
                case LED_FLAG_UNDERGLOW: {
                    rgb_matrix_set_flags(LED_FLAG_NONE);
                    rgb_matrix_disable_noeeprom();
                  }
                  break;
                default: {
                    rgb_matrix_set_flags(LED_FLAG_ALL);
                    rgb_matrix_enable_noeeprom();
                  }
                  break;
              }
            }
            return false;
        default:
            return true; //Process all other keycodes normally
    }
}

/* ---------------------------------------------------------------------------
 * Per-key colour overlay, driven live over raw HID through VIA's custom
 * channel (channel 0).  Packet: [ command, channel, value_id, payload... ]
 *   set 1: n, then n x (led, r, g, b)      paint up to 7 LEDs
 *   set 2: led | 0xFF                       clear one LED / all LEDs
 *   set 3: start, count, r, g, b            paint a range
 *   set 4: 0 | 1                            overlay off / on
 *   get 5:                                  -> led_count, enabled, version
 *   get 6: start                            -> n, then n x (is_set, r, g, b)
 * LEDs 0-66 are the keys, 67-104 the underglow ring.
 * ------------------------------------------------------------------------- */
#include "via.h"

#define PK_VERSION 1
#define PK_COUNT RGB_MATRIX_LED_COUNT

static uint8_t pk_rgb[PK_COUNT][3];
static uint8_t pk_mask[(PK_COUNT + 7) / 8];
static bool    pk_enabled = true;

static inline bool pk_is_set(uint8_t i) { return pk_mask[i >> 3] & (1 << (i & 7)); }

static void pk_paint(uint8_t i, uint8_t r, uint8_t g, uint8_t b) {
    if (i >= PK_COUNT) return;
    pk_rgb[i][0] = r;
    pk_rgb[i][1] = g;
    pk_rgb[i][2] = b;
    pk_mask[i >> 3] |= (1 << (i & 7));
}

bool rgb_matrix_indicators_advanced_user(uint8_t led_min, uint8_t led_max) {
    if (pk_enabled) {
        for (uint8_t i = led_min; i < led_max && i < PK_COUNT; i++) {
            if (pk_is_set(i)) rgb_matrix_set_color(i, pk_rgb[i][0], pk_rgb[i][1], pk_rgb[i][2]);
        }
    }
    return true;
}

void via_custom_value_command_kb(uint8_t *data, uint8_t length) {
    uint8_t *command = &data[0];
    uint8_t  channel = data[1];
    uint8_t  value   = data[2];
    uint8_t *p       = &data[3];

    if (channel != id_custom_channel) {
        *command = id_unhandled;
        return;
    }

    if (*command == id_custom_set_value) {
        switch (value) {
            case 1: {
                uint8_t n = p[0];
                if (n > 7) n = 7;
                for (uint8_t k = 0; k < n; k++) {
                    uint8_t *e = &p[1 + k * 4];
                    pk_paint(e[0], e[1], e[2], e[3]);
                }
                return;
            }
            case 2:
                if (p[0] == 0xFF) {
                    memset(pk_mask, 0, sizeof(pk_mask));
                } else if (p[0] < PK_COUNT) {
                    pk_mask[p[0] >> 3] &= ~(1 << (p[0] & 7));
                }
                return;
            case 3:
                for (uint16_t i = p[0]; i < (uint16_t)p[0] + p[1] && i < PK_COUNT; i++) {
                    pk_paint(i, p[2], p[3], p[4]);
                }
                return;
            case 4:
                pk_enabled = p[0] != 0;
                return;
        }
    } else if (*command == id_custom_get_value) {
        switch (value) {
            case 5:
                p[0] = PK_COUNT;
                p[1] = pk_enabled;
                p[2] = PK_VERSION;
                return;
            case 6: {
                uint8_t start = p[0];
                uint8_t n     = 0;
                for (; n < 7 && start + n < PK_COUNT; n++) {
                    uint8_t  i = start + n;
                    uint8_t *e = &p[2 + n * 4];
                    e[0]       = pk_is_set(i);
                    e[1]       = pk_rgb[i][0];
                    e[2]       = pk_rgb[i][1];
                    e[3]       = pk_rgb[i][2];
                }
                p[1] = n;
                return;
            }
        }
    } else if (*command == id_custom_save) {
        return; /* the overlay lives in RAM; the app re-sends it on connect */
    }

    *command = id_unhandled;
}

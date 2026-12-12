//! ALT Live — live key remapping and per-key colour for the Drop ALT (v1).
//!
//! Talks to the "ALT Live" QMK firmware over raw HID: the standard VIA
//! protocol for keymaps and background lighting, plus a custom channel for
//! per-LED colours.  Runs unchanged on macOS and Linux.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Vec2};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VID: u16 = 0x04D8;
const PID: u16 = 0xEED3;
const ROWS: usize = 5;
const COLS: usize = 15;
const LAYERS: usize = 4;
const LEDS: usize = 105;
const KEY_LEDS: usize = 67;
const UNIT: f32 = 46.0;
const PAD: f32 = 28.0;

const ACCENT: Color32 = Color32::from_rgb(255, 122, 26);
const KEY_BG: Color32 = Color32::from_rgb(35, 39, 45);
const KEY_EDGE: Color32 = Color32::from_rgb(52, 58, 66);

/// Underglow LEDs 67-104 in firmware coordinates: x 0-224, y 0-64 with y up.
const RING: [(f32, f32); 38] = [
    (1., 1.), (15., 0.), (31., 0.), (47., 0.), (63., 0.), (79., 0.), (95., 0.), (112., 0.), (128., 0.), (144., 0.),
    (160., 0.), (176., 0.), (192., 0.), (208., 0.), (222., 1.), (224., 13.), (224., 25.), (224., 38.), (224., 50.),
    (222., 62.), (191., 64.), (179., 64.), (167., 64.), (153., 64.), (139., 64.), (125., 64.), (112., 64.), (98., 64.),
    (84., 64.), (70., 64.), (56., 64.), (42., 64.), (28., 64.), (1., 62.), (0., 50.), (0., 38.), (0., 25.), (0., 13.),
];

const EFFECTS: [&str; 45] = [
    "Apagado", "Color sólido", "Letras / modificadores", "Degradado vertical", "Degradado horizontal", "Respiración",
    "Banda saturación", "Banda brillo", "Molinete saturación", "Molinete brillo", "Espiral saturación", "Espiral brillo",
    "Ciclo completo", "Ciclo izquierda-derecha", "Ciclo arriba-abajo", "Chevron arcoíris", "Ciclo fuera-dentro",
    "Ciclo fuera-dentro doble", "Ciclo molinete", "Ciclo espiral", "Faro doble", "Faro arcoíris", "Molinetes arcoíris",
    "Gotas", "Gotas de colores", "Respiración de tono", "Péndulo de tono", "Onda de tono", "Lluvia de píxeles",
    "Flujo de píxeles", "Fractal de píxeles", "Mapa de calor", "Lluvia digital", "Reactivo simple", "Reactivo",
    "Reactivo ancho", "Reactivo multi-ancho", "Reactivo cruz", "Reactivo multi-cruz", "Reactivo nexo",
    "Reactivo multi-nexo", "Salpicadura", "Multi-salpicadura", "Salpicadura sólida", "Multi-salpicadura sólida",
];

const SWATCHES: [[u8; 3]; 16] = [
    [255, 0, 0], [255, 122, 26], [255, 212, 0], [61, 220, 90], [0, 213, 255], [42, 107, 255], [160, 75, 255], [255, 63, 164],
    [255, 255, 255], [255, 179, 122], [255, 243, 160], [168, 240, 182], [164, 236, 255], [169, 194, 255], [212, 179, 255], [0, 0, 0],
];

/// One physical key: matrix position and where it sits, in key units.
struct KeyPos {
    row: usize,
    col: usize,
    x: f32,
    w: f32,
}

/// The ALT's 65% layout.  Keys are listed in LED order (LED n lights key n).
fn layout() -> Vec<KeyPos> {
    let mut k = Vec::with_capacity(KEY_LEDS);
    let mut add = |row, col, x, w| k.push(KeyPos { row, col, x, w });
    for c in 0..13 {
        add(0, c, c as f32, 1.0);
    }
    add(0, 13, 13.0, 2.0);
    add(0, 14, 15.0, 1.0);
    add(1, 0, 0.0, 1.5);
    for c in 1..13 {
        add(1, c, 0.5 + c as f32, 1.0);
    }
    add(1, 13, 13.5, 1.5);
    add(1, 14, 15.0, 1.0);
    add(2, 0, 0.0, 1.75);
    for c in 1..12 {
        add(2, c, 0.75 + c as f32, 1.0);
    }
    add(2, 13, 12.75, 2.25);
    add(2, 14, 15.0, 1.0);
    add(3, 0, 0.0, 2.25);
    for c in 2..12 {
        add(3, c, 0.25 + c as f32, 1.0);
    }
    add(3, 12, 12.25, 1.75);
    add(3, 13, 14.0, 1.0);
    add(3, 14, 15.0, 1.0);
    add(4, 0, 0.0, 1.25);
    add(4, 1, 1.25, 1.25);
    add(4, 2, 2.5, 1.25);
    add(4, 6, 3.75, 6.25);
    add(4, 10, 10.0, 1.0);
    add(4, 11, 11.0, 1.0);
    add(4, 12, 13.0, 1.0);
    add(4, 13, 14.0, 1.0);
    add(4, 14, 15.0, 1.0);
    k
}

/// Keycode palette, grouped for the picker.
fn keycode_groups() -> Vec<(&'static str, Vec<(u16, String)>)> {
    let seq = |start: u16, labels: &[&str]| -> Vec<(u16, String)> {
        labels.iter().enumerate().map(|(i, l)| (start + i as u16, l.to_string())).collect()
    };
    let letters: Vec<(u16, String)> = ('A'..='Z').enumerate().map(|(i, c)| (0x04 + i as u16, c.to_string())).collect();
    let mut symbols = seq(0x1E, &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]);
    symbols.extend(seq(0x2D, &["-", "=", "[", "]", "\\"]));
    symbols.extend(seq(0x33, &[";", "'", "`", ",", ".", "/"]));
    let mut function: Vec<(u16, String)> = (1..=12).map(|i| (0x39 + i, format!("F{i}"))).collect();
    function.extend((13..=24).map(|i| (0x68 + i - 13, format!("F{i}"))));
    let own = |v: &[(u16, &str)]| -> Vec<(u16, String)> { v.iter().map(|(c, n)| (*c, n.to_string())).collect() };
    vec![
        ("Letras", letters),
        ("Números y símbolos", symbols),
        ("Edición", own(&[
            (0x29, "Esc"), (0x2B, "Tab"), (0x39, "Caps"), (0x28, "Enter"), (0x2A, "Bksp"), (0x2C, "Space"), (0x4C, "Del"),
            (0x49, "Ins"), (0x4A, "Home"), (0x4D, "End"), (0x4B, "PgUp"), (0x4E, "PgDn"), (0x52, "Up"), (0x51, "Down"),
            (0x50, "Left"), (0x4F, "Right"), (0x46, "PrtSc"), (0x47, "ScrLk"), (0x48, "Pause"), (0x65, "Menu"),
        ])),
        ("Modificadores", seq(0xE0, &["LCtrl", "LShift", "LAlt", "LCmd", "RCtrl", "RShift", "RAlt", "RCmd"])),
        ("Función", function),
        ("Multimedia", own(&[
            (0xA8, "Mute"), (0xA9, "Vol+"), (0xAA, "Vol-"), (0xAE, "Play"), (0xAB, "Next"), (0xAC, "Prev"), (0xAD, "Stop"),
            (0xBD, "Bri+"), (0xBE, "Bri-"), (0xC1, "MsnCtl"), (0xC2, "Lpad"),
        ])),
        ("Capas", own(&[
            (0x5221, "MO(1)"), (0x5222, "MO(2)"), (0x5223, "MO(3)"), (0x5261, "TG(1)"), (0x5262, "TG(2)"), (0x5263, "TG(3)"),
            (0x5200, "TO(0)"), (0x5201, "TO(1)"), (0x5202, "TO(2)"), (0x5203, "TO(3)"),
        ])),
        ("Luces", seq(0x7820, &["RGB on/off", "Efecto+", "Efecto-", "Tono+", "Tono-", "Sat+", "Sat-", "Brillo+", "Brillo-", "Vel+", "Vel-"])),
        ("Teclado", own(&[
            (0x0000, "Nada"), (0x0001, "Trns"), (0x7013, "NKRO"), (0x7E00, "USB auto"), (0x7E01, "GCR"), (0x7E02, "Debug"),
            (0x7E06, "Flash"),
        ])),
    ]
}

/// A key pressed on the host -> HID keycode, for "capture a keypress".
fn hid_from_key(key: egui::Key) -> Option<u16> {
    use egui::Key::*;
    let name = key.name();
    if name.len() == 1 {
        let c = name.as_bytes()[0];
        if c.is_ascii_uppercase() {
            return Some(0x04 + (c - b'A') as u16);
        }
        if (b'1'..=b'9').contains(&c) {
            return Some(0x1E + (c - b'1') as u16);
        }
        if c == b'0' {
            return Some(0x27);
        }
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return match n {
            1..=12 => Some(0x39 + n),
            13..=24 => Some(0x68 + n - 13),
            _ => None,
        };
    }
    Some(match key {
        Enter => 0x28,
        Escape => 0x29,
        Backspace => 0x2A,
        Tab => 0x2B,
        Space => 0x2C,
        Minus => 0x2D,
        Equals => 0x2E,
        OpenBracket => 0x2F,
        CloseBracket => 0x30,
        Backslash => 0x31,
        Semicolon => 0x33,
        Quote => 0x34,
        Backtick => 0x35,
        Comma => 0x36,
        Period => 0x37,
        Slash => 0x38,
        Insert => 0x49,
        Home => 0x4A,
        PageUp => 0x4B,
        Delete => 0x4C,
        End => 0x4D,
        PageDown => 0x4E,
        ArrowRight => 0x4F,
        ArrowLeft => 0x50,
        ArrowDown => 0x51,
        ArrowUp => 0x52,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// HID transport
// ---------------------------------------------------------------------------

struct Link {
    dev: HidDevice,
    name: String,
}

impl Link {
    /// Find the keyboard's raw HID interface (usage page 0xFF60, usage 0x61).
    fn open(api: &mut HidApi) -> Result<Link, String> {
        api.refresh_devices().map_err(|e| e.to_string())?;
        let mut seen = false;
        let mut candidates = Vec::new();
        for d in api.device_list() {
            if d.vendor_id() != VID || d.product_id() != PID {
                continue;
            }
            seen = true;
            let exact = d.usage_page() == 0xFF60 && d.usage() == 0x61;
            // Some backends cannot report usage pages; probe those interfaces instead.
            if exact || d.usage_page() == 0 {
                candidates.push((exact, d.path().to_owned(), d.product_string().unwrap_or("ALT Keyboard").to_string()));
            }
        }
        candidates.sort_by_key(|c| !c.0);
        let mut last = String::from("No encuentro la interfaz de configuración del teclado.");
        for (_, path, name) in candidates {
            match api.open_path(&path) {
                Ok(dev) => {
                    let link = Link { dev, name };
                    match link.req(&[0x01]) {
                        Ok(r) if r[0] == 0x01 => return Ok(link),
                        Ok(_) => last = "El teclado no habla el protocolo VIA.".into(),
                        Err(e) => last = e,
                    }
                }
                Err(e) => last = format!("No pude abrir el teclado: {e}"),
            }
        }
        if seen { Err(last) } else { Err(String::new()) }
    }

    /// Send one 32-byte VIA packet and wait for the echo.
    fn req(&self, bytes: &[u8]) -> Result<[u8; 32], String> {
        let mut out = [0u8; 33]; // leading report id 0
        out[1..1 + bytes.len()].copy_from_slice(bytes);
        self.dev.write(&out).map_err(|e| format!("Error al enviar: {e}"))?;
        let mut inp = [0u8; 32];
        let n = self.dev.read_timeout(&mut inp, 1000).map_err(|e| format!("Error al leer: {e}"))?;
        if n == 0 {
            return Err("El teclado no respondió.".into());
        }
        Ok(inp)
    }
}

// ---------------------------------------------------------------------------
// Saved profile
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
struct Light {
    effect: u8,
    bri: u8,
    spd: u8,
    hue: u8,
    sat: u8,
}

impl Default for Light {
    fn default() -> Self {
        Light { effect: 1, bri: 128, spd: 128, hue: 0, sat: 255 }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Profile {
    /// LED index -> colour.
    #[serde(default)]
    colors: BTreeMap<u8, [u8; 3]>,
    /// layer * 75 + row * 15 + col -> keycode, for keys the user changed.
    #[serde(default)]
    keys: BTreeMap<u16, u16>,
    #[serde(default)]
    light: Option<Light>,
}

fn profile_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("alt-live").join("profile.json")
}

impl Profile {
    fn load() -> Profile {
        std::fs::read_to_string(profile_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn save(&self) {
        let path = profile_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Color,
    Keys,
}

struct App {
    tx: Sender<Cmd>,
    rx: Receiver<Evt>,
    snap: Arc<Mutex<Snapshot>>,
    status: String,
    status_ok: bool,

    layout: Vec<KeyPos>,
    groups: Vec<(&'static str, Vec<(u16, String)>)>,
    names: HashMap<u16, String>,

    mode: Mode,
    layer: usize,
    erase: bool,
    color: [u8; 3],
    sel: Option<usize>,
    capturing: bool,
    hex: String,
    confirm_reset: bool,

    keymap: Vec<[u16; ROWS * COLS]>,
    colors: [Option<[u8; 3]>; LEDS],
    light: Light,

    profile: Profile,
    dirty_since: Option<Instant>,
    light_save_at: Option<Instant>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(16, 18, 20);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke.color = Color32::from_rgb(20, 16, 12);
        cc.egui_ctx.set_visuals(visuals);

        let groups = keycode_groups();
        let names = groups.iter().flat_map(|(_, l)| l.iter().cloned()).collect();
        let profile = Profile::load();
        let mut colors = [None; LEDS];
        for (i, c) in &profile.colors {
            if (*i as usize) < LEDS {
                colors[*i as usize] = Some(*c);
            }
        }
        let snap = Arc::new(Mutex::new(Snapshot {
            colors: colors.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))).collect(),
            keys: profile.keys.iter().map(|(k, v)| (*k, *v)).collect(),
        }));
        let (tx, cmd_rx) = mpsc::channel();
        let (evt_tx, rx) = mpsc::channel();
        let (thread_snap, ctx) = (snap.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || hid_thread(cmd_rx, evt_tx, thread_snap, ctx));
        App {
            tx,
            rx,
            snap,
            status: "Buscando el teclado…".into(),
            status_ok: false,
            layout: layout(),
            groups,
            names,
            mode: Mode::Color,
            layer: 0,
            erase: false,
            color: [255, 122, 26],
            sel: None,
            capturing: false,
            hex: String::new(),
            confirm_reset: false,
            keymap: vec![[0; ROWS * COLS]; LAYERS],
            colors,
            light: profile.light.unwrap_or_default(),
            profile,
            dirty_since: None,
            light_save_at: None,
        }
    }

    fn kc_name(&self, kc: u16) -> String {
        self.names.get(&kc).cloned().unwrap_or_else(|| format!("{kc:04X}"))
    }

    /// Queue a packet for the keyboard (dropped while it is disconnected).
    fn send(&mut self, bytes: &[u8]) {
        if self.status_ok {
            let _ = self.tx.send(Cmd::Send(bytes.to_vec()));
        }
    }

    /// Apply what the HID thread reports.
    fn poll_events(&mut self) {
        while let Ok(evt) = self.rx.try_recv() {
            match evt {
                Evt::Connected(st) => {
                    self.status = st.status;
                    self.status_ok = true;
                    self.keymap = st.keymap;
                    self.colors = st.colors;
                    self.light = st.light;
                }
                Evt::Down(text) => {
                    self.status = text;
                    self.status_ok = false;
                }
            }
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty_since = Some(Instant::now());
        // Keep the HID thread's copy current: it restores this after a reconnect.
        if let Ok(mut snap) = self.snap.lock() {
            snap.colors = self.colors.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))).collect();
            snap.keys = self.profile.keys.iter().map(|(k, v)| (*k, *v)).collect();
        }
    }

    fn flush_profile(&mut self) {
        self.profile.colors = self.colors.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i as u8, c))).collect();
        self.profile.light = Some(self.light);
        self.profile.save();
        self.dirty_since = None;
    }

    fn set_led(&mut self, led: usize, color: Option<[u8; 3]>) {
        if self.colors[led] == color {
            return;
        }
        self.colors[led] = color;
        match color {
            Some(c) => self.send(&[0x07, 0, 1, 1, led as u8, c[0], c[1], c[2]]),
            None => self.send(&[0x07, 0, 2, led as u8]),
        };
        self.mark_dirty();
    }

    fn fill(&mut self, from: usize, count: usize) {
        let c = self.color;
        for i in from..from + count {
            self.colors[i] = Some(c);
        }
        self.send(&[0x07, 0, 3, from as u8, count as u8, c[0], c[1], c[2]]);
        self.mark_dirty();
    }

    fn clear_all(&mut self) {
        self.colors = [None; LEDS];
        self.send(&[0x07, 0, 2, 0xFF]);
        self.mark_dirty();
    }

    fn assign(&mut self, kc: u16) {
        let Some(i) = self.sel else { return };
        let l = self.layer;
        self.keymap[l][i] = kc;
        self.profile.keys.insert((l * ROWS * COLS + i) as u16, kc);
        self.send(&[0x05, l as u8, (i / COLS) as u8, (i % COLS) as u8, (kc >> 8) as u8, kc as u8]);
        self.mark_dirty();
    }

    fn reset_keymap(&mut self) {
        self.profile.keys.clear();
        self.mark_dirty(); // the HID thread must see the cleared list before it re-reads
        let _ = self.tx.send(Cmd::Reset);
    }

    fn push_light(&mut self, old: Light) {
        let l = self.light;
        if l.effect != old.effect {
            self.send(&[0x07, 3, 2, l.effect]);
        }
        if l.bri != old.bri {
            self.send(&[0x07, 3, 1, l.bri]);
        }
        if l.spd != old.spd {
            self.send(&[0x07, 3, 3, l.spd]);
        }
        if l.hue != old.hue || l.sat != old.sat {
            self.send(&[0x07, 3, 4, l.hue, l.sat]);
        }
        self.light_save_at = Some(Instant::now() + Duration::from_millis(800));
        self.mark_dirty();
    }

    // ----- UI -----

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("ALT LIVE").strong().size(15.0));
            ui.add_space(12.0);
            let color = if self.status_ok { Color32::from_rgb(95, 208, 138) } else { Color32::from_rgb(255, 150, 120) };
            ui.label(RichText::new(&self.status).color(color));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.selectable_label(self.mode == Mode::Color, "Colores").clicked() {
                self.mode = Mode::Color;
                self.capturing = false;
            }
            if ui.selectable_label(self.mode == Mode::Keys, "Teclas").clicked() {
                self.mode = Mode::Keys;
            }
            ui.separator();
            for l in 0..LAYERS {
                let text = if l == 1 { "Capa 1 (Fn)".to_string() } else { format!("Capa {l}") };
                if ui.selectable_label(self.layer == l, text).clicked() {
                    self.layer = l;
                }
            }
        });
    }

    fn board(&mut self, ui: &mut egui::Ui) {
        let size = Vec2::new(16.0 * UNIT + 2.0 * PAD, 5.0 * UNIT + 2.0 * PAD);
        let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
        let frame = resp.rect;
        painter.rect_filled(frame, 14.0, Color32::from_rgb(11, 12, 14));

        let key_rect = |k: &KeyPos| {
            Rect::from_min_size(frame.min + Vec2::new(PAD + k.x * UNIT, PAD + k.row as f32 * UNIT), Vec2::new(k.w * UNIT, UNIT)).shrink(2.0)
        };
        let ring_rect = |n: usize| {
            let (x, y) = RING[n];
            let center = frame.min + Vec2::new(10.0 + (frame.width() - 20.0) * x / 224.0, 10.0 + (frame.height() - 20.0) * (64.0 - y) / 64.0);
            let vertical = (x <= 1.0 || x >= 222.0) && y > 5.0 && y < 60.0;
            Rect::from_center_size(center, if vertical { Vec2::new(8.0, 14.0) } else { Vec2::new(14.0, 8.0) })
        };

        // Which LED is under the pointer?
        let pointer = ui.input(|i| i.pointer.latest_pos()).filter(|p| frame.contains(*p));
        let hit = pointer.and_then(|p| {
            self.layout.iter().position(|k| key_rect(k).contains(p)).or_else(|| (0..RING.len()).find(|&n| ring_rect(n).expand(3.0).contains(p)).map(|n| KEY_LEDS + n))
        });

        for (led, k) in self.layout.iter().enumerate() {
            let rect = key_rect(k);
            let idx = k.row * COLS + k.col;
            let kc = self.keymap[self.layer][idx];
            let painted = self.colors[led];
            let selected = self.mode == Mode::Keys && self.sel == Some(idx);
            painter.rect_filled(rect, 6.0, if selected { ACCENT } else { KEY_EDGE });
            let fill = painted.map(|c| Color32::from_rgb(c[0], c[1], c[2])).unwrap_or(KEY_BG);
            painter.rect_filled(rect.shrink(if selected { 2.0 } else { 1.0 }), 5.0, fill);
            let text = match painted {
                Some(c) if 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32 > 140.0 => Color32::from_rgb(17, 17, 17),
                Some(_) => Color32::WHITE,
                None if kc == 1 => Color32::from_rgb(90, 98, 109),
                None => Color32::from_rgb(230, 232, 235),
            };
            painter.text(rect.center(), Align2::CENTER_CENTER, self.kc_name(kc), FontId::monospace(11.0), text);
            if self.mode == Mode::Keys && self.profile.keys.contains_key(&((self.layer * ROWS * COLS + idx) as u16)) {
                painter.circle_filled(rect.right_top() + Vec2::new(-7.0, 7.0), 2.5, ACCENT);
            }
        }
        for n in 0..RING.len() {
            let rect = ring_rect(n);
            painter.rect_filled(rect, 3.0, KEY_EDGE);
            let fill = self.colors[KEY_LEDS + n].map(|c| Color32::from_rgb(c[0], c[1], c[2])).unwrap_or(KEY_BG);
            painter.rect_filled(rect.shrink(1.0), 2.0, fill);
        }

        let (primary, secondary) = ui.input(|i| (i.pointer.primary_down(), i.pointer.secondary_down()));
        match self.mode {
            Mode::Color => {
                if let Some(led) = hit {
                    if (primary || secondary) && (resp.hovered() || resp.dragged()) {
                        let erase = secondary || self.erase;
                        self.set_led(led, if erase { None } else { Some(self.color) });
                    }
                }
            }
            Mode::Keys => {
                if resp.clicked() {
                    if let Some(led) = hit.filter(|&l| l < KEY_LEDS) {
                        let k = &self.layout[led];
                        self.sel = Some(k.row * COLS + k.col);
                    }
                }
            }
        }

        ui.add_space(10.0);
        let hint = match self.mode {
            Mode::Color => "Clic o arrastra para pintar teclas y el borde. Clic derecho borra. Las teclas sin pintar muestran la iluminación de fondo.",
            Mode::Keys if self.capturing => "Pulsa la tecla que quieres asignar…",
            Mode::Keys => "Elige una tecla y después su nueva función en el panel.",
        };
        ui.label(RichText::new(hint).weak());
    }

    fn color_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("COLOR POR TECLA").small().weak());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut self.color);
            if ui.selectable_label(!self.erase, "Pintar").clicked() {
                self.erase = false;
            }
            if ui.selectable_label(self.erase, "Borrar").clicked() {
                self.erase = true;
            }
        });
        ui.add_space(4.0);
        for row in SWATCHES.chunks(8) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for c in row {
                    let button = egui::Button::new("").fill(Color32::from_rgb(c[0], c[1], c[2])).min_size(Vec2::splat(26.0));
                    if ui.add(button).clicked() {
                        self.color = *c;
                        self.erase = false;
                    }
                }
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Todas las teclas").clicked() {
                self.fill(0, KEY_LEDS);
            }
            if ui.button("Borde").clicked() {
                self.fill(KEY_LEDS, LEDS - KEY_LEDS);
            }
        });
        if ui.button("Quitar todos los colores").clicked() {
            self.clear_all();
        }
    }

    fn keys_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("ASIGNAR TECLA").small().weak());
        ui.add_space(4.0);
        match self.sel {
            Some(i) => ui.label(format!("Capa {} · fila {}, col {} · ahora: {}", self.layer, i / COLS, i % COLS, self.kc_name(self.keymap[self.layer][i]))),
            None => ui.label(RichText::new("Elige una tecla en el teclado.").weak()),
        };
        ui.horizontal(|ui| {
            if ui.selectable_label(self.capturing, "Capturar pulsación").clicked() {
                self.capturing = !self.capturing;
            }
            ui.add(egui::TextEdit::singleline(&mut self.hex).hint_text("hex").desired_width(52.0));
            if ui.button("Fijar").clicked() {
                if let Ok(kc) = u16::from_str_radix(self.hex.trim().trim_start_matches("0x"), 16) {
                    self.assign(kc);
                }
            }
        });
        ui.add_space(4.0);
        let mut picked = None;
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for (title, list) in &self.groups {
                ui.label(RichText::new(*title).small().weak());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (kc, name) in list {
                        if ui.small_button(RichText::new(name).monospace()).clicked() {
                            picked = Some(*kc);
                        }
                    }
                });
                ui.add_space(4.0);
            }
        });
        if let Some(kc) = picked {
            self.assign(kc);
        }
        ui.add_space(6.0);
        if self.confirm_reset {
            ui.horizontal(|ui| {
                ui.label("¿Restaurar todo?");
                if ui.button("Sí").clicked() {
                    self.confirm_reset = false;
                    self.reset_keymap();
                }
                if ui.button("No").clicked() {
                    self.confirm_reset = false;
                }
            });
        } else if ui.button("Restaurar teclas de fábrica").clicked() {
            self.confirm_reset = true;
        }
    }

    fn light_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("ILUMINACIÓN DE FONDO").small().weak());
        ui.add_space(4.0);
        let old = self.light;
        let mut effect = (self.light.effect as usize).min(EFFECTS.len() - 1);
        egui::ComboBox::from_id_salt("effect").width(260.0).selected_text(EFFECTS[effect]).show_ui(ui, |ui| {
            for (i, name) in EFFECTS.iter().enumerate() {
                ui.selectable_value(&mut effect, i, *name);
            }
        });
        self.light.effect = effect as u8;
        ui.add(egui::Slider::new(&mut self.light.bri, 0..=255).text("Brillo"));
        ui.add(egui::Slider::new(&mut self.light.spd, 0..=255).text("Velocidad"));
        ui.add(egui::Slider::new(&mut self.light.hue, 0..=255).text("Tono"));
        ui.add(egui::Slider::new(&mut self.light.sat, 0..=255).text("Saturación"));
        if self.light != old {
            self.push_light(old);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.poll_events();
        if self.light_save_at.is_some_and(|t| now >= t) {
            self.light_save_at = None;
            self.send(&[0x09, 3]);
        }
        if self.dirty_since.is_some_and(|t| now.duration_since(t) > Duration::from_millis(400)) {
            self.flush_profile();
        }

        if self.capturing {
            let pressed = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, .. } => Some(*key),
                    _ => None,
                })
            });
            if let Some(key) = pressed {
                self.capturing = false;
                if let Some(kc) = hid_from_key(key) {
                    self.assign(kc);
                }
            }
        }

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(8.0);
            self.top_bar(ui);
            ui.add_space(8.0);
        });
        egui::SidePanel::right("side").exact_width(300.0).show(ctx, |ui| {
            ui.add_space(10.0);
            match self.mode {
                Mode::Color => self.color_panel(ui),
                Mode::Keys => self.keys_panel(ui),
            }
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            self.light_panel(ui);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);
            egui::ScrollArea::horizontal().show(ui, |ui| self.board(ui));
        });

        // Keep ticking for reconnects and deferred saves.
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty_since.is_some() {
            self.flush_profile();
        }
    }
}

// ---------------------------------------------------------------------------
// HID thread: all device I/O happens here, never on the window's thread
// ---------------------------------------------------------------------------

enum Cmd {
    Send(Vec<u8>),
    /// Factory-reset the keymap, then read everything back.
    Reset,
}

enum Evt {
    Connected(Box<DeviceState>),
    Down(String),
}

struct DeviceState {
    status: String,
    keymap: Vec<[u16; ROWS * COLS]>,
    colors: [Option<[u8; 3]>; LEDS],
    light: Light,
}

/// What the user has set, to push back after the keyboard loses it.
#[derive(Clone, Default)]
struct Snapshot {
    colors: Vec<(usize, [u8; 3])>,
    keys: Vec<(u16, u16)>,
}

/// Read the keyboard's state, then push back whatever a power cycle lost.
fn handshake(link: &Link, snap: &Snapshot) -> Result<DeviceState, String> {
    let v = link.req(&[0x01])?;
    let info = link.req(&[0x08, 0, 5])?;
    if info[0] == 0xFF {
        return Err("El teclado responde a VIA pero no tiene el firmware ALT Live.".into());
    }

    // Keymap: 4 layers x 75 positions x 2 bytes, 28 bytes per packet.
    let total = LAYERS * ROWS * COLS * 2;
    let mut buf = vec![0u8; total];
    let mut off = 0;
    while off < total {
        let n = (total - off).min(28);
        let r = link.req(&[0x12, (off >> 8) as u8, off as u8, n as u8])?;
        buf[off..off + n].copy_from_slice(&r[4..4 + n]);
        off += n;
    }
    let mut keymap = vec![[0u16; ROWS * COLS]; LAYERS];
    for l in 0..LAYERS {
        for i in 0..ROWS * COLS {
            let o = (l * ROWS * COLS + i) * 2;
            keymap[l][i] = u16::from_be_bytes([buf[o], buf[o + 1]]);
        }
    }

    // Per-key colours currently held by the keyboard.
    let mut colors = [None; LEDS];
    let mut start = 0;
    while start < LEDS {
        let r = link.req(&[0x08, 0, 6, start as u8])?;
        for k in 0..(r[4] as usize).min(7) {
            let o = 5 + k * 4;
            if start + k < LEDS && r[o] != 0 {
                colors[start + k] = Some([r[o + 1], r[o + 2], r[o + 3]]);
            }
        }
        start += 7;
    }
    if colors.iter().all(Option::is_none) {
        // Colours live in the keyboard's RAM: restore them from the profile.
        for chunk in snap.colors.chunks(7) {
            let mut p = vec![0x07, 0, 1, chunk.len() as u8];
            for (i, c) in chunk {
                p.extend_from_slice(&[*i as u8, c[0], c[1], c[2]]);
                colors[*i] = Some(*c);
            }
            link.req(&p)?;
        }
    }

    // Re-apply remapped keys the keyboard no longer has.
    for &(slot, kc) in &snap.keys {
        let (l, i) = (slot as usize / (ROWS * COLS), slot as usize % (ROWS * COLS));
        if l < LAYERS && keymap[l][i] != kc {
            link.req(&[0x05, l as u8, (i / COLS) as u8, (i % COLS) as u8, (kc >> 8) as u8, kc as u8])?;
            keymap[l][i] = kc;
        }
    }

    // Background lighting: the keyboard is the source of truth.
    let hs = link.req(&[0x08, 3, 4])?;
    let light = Light {
        bri: link.req(&[0x08, 3, 1])?[3],
        effect: link.req(&[0x08, 3, 2])?[3],
        spd: link.req(&[0x08, 3, 3])?[3],
        hue: hs[3],
        sat: hs[4],
    };

    let status = format!("Conectado · {} · VIA {} · {} LEDs", link.name, u16::from_be_bytes([v[1], v[2]]), info[3]);
    Ok(DeviceState { status, keymap, colors, light })
}

fn hid_thread(rx: Receiver<Cmd>, tx: Sender<Evt>, snap: Arc<Mutex<Snapshot>>, ctx: egui::Context) {
    let mut api = HidApi::new().ok();
    let mut link: Option<Link> = None;
    loop {
        let Some(l) = link.as_ref() else {
            // Not connected: discard stale commands, then look for the keyboard.
            loop {
                match rx.try_recv() {
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            let opened = match api.as_mut() {
                Some(api) => Link::open(api),
                None => Err("No pude iniciar el acceso a dispositivos HID.".to_string()),
            };
            let current = snap.lock().map(|s| s.clone()).unwrap_or_default();
            match opened.and_then(|l| handshake(&l, &current).map(|st| (l, st))) {
                Ok((l, st)) => {
                    link = Some(l);
                    let _ = tx.send(Evt::Connected(Box::new(st)));
                }
                Err(e) => {
                    let text = if e.is_empty() { "Buscando el teclado… (conéctalo por USB)".to_string() } else { e };
                    let _ = tx.send(Evt::Down(text));
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
            ctx.request_repaint();
            continue;
        };
        let failure = match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Cmd::Send(bytes)) => l.req(&bytes).err(),
            Ok(Cmd::Reset) => {
                let _ = l.req(&[0x06]);
                link = None; // reconnect to read the factory keymap back
                continue;
            }
            Err(RecvTimeoutError::Timeout) => l.req(&[0x01]).err(), // notice an unplug
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Some(e) = failure {
            link = None;
            let _ = tx.send(Evt::Down(format!("Conexión perdida: {e}")));
            ctx.request_repaint();
        }
    }
}

/// `alt-live --probe`: check the link to the keyboard from a terminal, no window.
fn probe() -> Result<(), String> {
    let mut api = HidApi::new().map_err(|e| e.to_string())?;
    let link = Link::open(&mut api).map_err(|e| if e.is_empty() { "No hay ningún ALT conectado.".to_string() } else { e })?;
    let v = link.req(&[0x01])?;
    println!("Teclado: {} · VIA {}", link.name, u16::from_be_bytes([v[1], v[2]]));
    let info = link.req(&[0x08, 0, 5])?;
    if info[0] == 0xFF {
        return Err("Sin firmware ALT Live (el canal de color por tecla no responde).".into());
    }
    println!("ALT Live v{} · {} LEDs · capa de color {}", info[5], info[3], if info[4] != 0 { "activa" } else { "inactiva" });
    let row = link.req(&[0x12, 0, 0, 28])?;
    let codes: Vec<String> = row[4..32].chunks(2).map(|c| format!("{:04X}", u16::from_be_bytes([c[0], c[1]]))).collect();
    println!("Capa 0, primeras teclas: {}", codes.join(" "));
    Ok(())
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--probe") {
        if let Err(e) = probe() {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1150.0, 620.0]).with_min_inner_size([760.0, 520.0]).with_title("ALT Live"),
        ..Default::default()
    };
    eframe::run_native("ALT Live", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

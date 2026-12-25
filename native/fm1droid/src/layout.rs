//! A panel layout that adapts to the screen's shape. The panel is always 820 logical pixels
//! tall; its width follows the screen (1280 up to 1900), and the blocks of controls are spread
//! over it: the side columns grow, the keyboard stretches, the screen stays in the middle.
//!
//! Made for fingers, not a copy of the hardware's face: each endless encoder is a strip with
//! a - and a + button (one click each) around a ribbon to slide, and MASTER is a fader. The
//! ribbon has no handle on purpose: the firmware only ever sees clicks, so the app does not
//! know a value to put a handle at. Each says what it does now and its value, as the firmware tells it.
//! The user can switch to round knobs instead: they take the strips' place, nothing else moves.
//! Drawing and hit-testing both come from the same `Layout`, so they cannot disagree.
//! Primitives (rrect, text...) are the vendor panel's; positions are ours.

use crate::carnatic::{Cap, Label};
use crate::panel;

/// The classic grey panel.
const THEME: &panel::Theme = &panel::THEMES[0].2;

pub const H: usize = 820;
pub const MIN_W: usize = 1280;
pub const MAX_W: usize = 1900;

/// The screen's bezel, and the least gap between it and a side column.
const BEZEL: f32 = 516.0;
const GAP: f32 = 8.0;
/// The four rows of strips in each side column: first label, pitch, label height, strip height.
const ROW0: f32 = 22.0;
const ROW: f32 = 88.0;
/// (over a knob; a strip carries its name inside)
const LABEL: f32 = 20.0;
const STRIP: f32 = 80.0;
/// The - and + buttons at a strip's ends.
const STEP_W: f32 = 66.0;
/// Ribbon travel per click: a careful drag moves it with the finger (PanelTouch.SLOW_STEP).
const RIB: f32 = 32.0;
/// The fader's handle.
const CAP_W: f32 = 44.0;
/// The knobs of the other look, two by two in each side column.
const KNOB_R: f32 = 62.0;

const KEY_TOP: u32 = 0x6a5557;
const KEY_BOT: u32 = 0x4f3f42;
const KEY_LINE: u32 = 0x8f7c7e;

/// What a finger is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ctl {
    /// an encoder's ribbon or knob (index into `panel::ENCS`)
    Enc(usize),
    /// an encoder's - or + button
    Step(usize, i32),
    Pot,
    Btn(u8),
    Key(u8),
}

pub struct Layout {
    pub w: usize,
    /// round knobs instead of strips and a fader
    pub knobs: bool,
    pub lcd: (f32, f32),
    pub bezel: [f32; 4],
    /// whole strips, buttons included (or the squares around the knobs): (x, y, w, h), in the order of `panel::ENCS`
    pub encs: [[f32; 4]; 7],
    pub pot: [f32; 4],
    /// (label, matrix id, x, y, w, h)
    pub buttons: Vec<(&'static str, u8, f32, f32, f32, f32)>,
    /// (matrix id, x, y, w, h, black)
    pub keys: Vec<(u8, f32, f32, f32, f32, bool)>,
    pub tray_oct: [f32; 4],
    pub tray_btn: [f32; 4],
    pub tray_keys: [f32; 4],
    pub play_rec: [f32; 4],
    /// where the app's floating menu button sits (a free spot, in logical pixels)
    pub menu: (f32, f32),
}

impl Layout {
    pub fn new(w: usize, knobs: bool) -> Layout {
        let w = w.clamp(MIN_W, MAX_W);
        let wf = w as f32;
        let m = 34.0;
        // the side columns share what the screen leaves, up to a comfortable width
        let sides = wf - 2.0 * m - BEZEL - 2.0 * GAP;
        let (left_w, right_w) = ((sides * 0.45).min(400.0), (sides * 0.55).min(400.0));
        let g = (wf - 2.0 * m - left_w - right_w - BEZEL) / 2.0;
        let (lx, rx) = (m, wf - m - right_w);
        let cx0 = lx + left_w + g;

        let row = |x: f32, w: f32, i: usize| {
            if knobs {
                let (cx, y) = (x + w * (0.25 + 0.5 * (i % 2) as f32), ROW0 + (i / 2) as f32 * 2.0 * ROW + LABEL + 6.0);
                return [cx - KNOB_R, y, 2.0 * KNOB_R, 2.0 * KNOB_R];
            }
            [x, ROW0 + 4.0 + i as f32 * ROW, w, STRIP]
        };
        let pot = row(lx, left_w, 0);
        // SELECT, PRESETS, ALGORITHM after MASTER; KNOB1..4 on the right side
        let encs = std::array::from_fn(|i| if i < 3 { row(lx, left_w, i + 1) } else { row(rx, right_w, i - 3) });

        // under the strips: octaves (and the app's menu) at the left, the buttons at the right
        let (ty, th, pad, gap) = (ROW0 + 4.0 * ROW + 4.0, 170.0, 9.0, 6.0);
        let bh = (th - 2.0 * pad - gap) / 2.0;
        let (ow, bw) = ((left_w - 2.0 * pad - gap) / 2.0, (right_w - 2.0 * pad - 5.0 * gap) / 6.0);
        let cell = |c: usize, r: usize| (rx + pad + c as f32 * (bw + gap), ty + pad + r as f32 * (bh + gap));
        let buttons = panel::buttons()
            .into_iter()
            .map(|(name, id, ..)| {
                if id < 2 {
                    return (name, id, lx + pad + id as f32 * (ow + gap), ty + pad, ow, bh);
                }
                let (x, y) = cell((id as usize - 2) % 6, (id as usize - 2) / 6);
                (name, id, x, y, bw, bh)
            })
            .collect();
        let (px, py) = cell(4, 1);
        let play_rec = [px - 3.0, py - 3.0, 2.0 * bw + gap + 6.0, bh + 6.0];
        let menu = (lx + left_w / 2.0, ty + pad + gap + bh * 1.5);

        // the keyboard tray spans the whole body; 16 white keys share its width
        let tray = [m, 562.0, wf - 2.0 * m, 236.0];
        let p = (tray[2] - 54.0) / 15.85;
        let (kw, gap, x0) = (0.85 * p, 0.15 * p, tray[0] + 27.0);
        let mut keys = Vec::new();
        let whites = [0u8, 2, 4, 6, 7, 9, 11, 12, 14, 16, 18, 19, 21, 23, 24, 26];
        for (i, n) in whites.iter().enumerate() {
            keys.push((14 + n, x0 + i as f32 * p, 680.0, kw, 106.0, false));
        }
        let blacks = [(1u8, 0usize), (3, 1), (5, 2), (8, 4), (10, 5), (13, 7), (15, 8), (17, 9), (20, 11), (22, 12), (25, 14)];
        for (n, after) in blacks {
            let cx = x0 + (after + 1) as f32 * p - gap / 2.0;
            keys.push((14 + n, cx - kw / 2.0, 574.0, kw, 94.0, true));
        }

        Layout {
            w,
            knobs,
            lcd: (cx0 + 18.0, 42.0),
            bezel: [cx0, 24.0, BEZEL, BEZEL],
            encs,
            pot,
            buttons,
            keys,
            tray_oct: [lx, ty, left_w, th],
            tray_btn: [rx, ty, right_w, th],
            tray_keys: tray,
            play_rec,
            menu,
        }
    }

    /// What is at (x, y) in logical pixels.
    pub fn hit(&self, x: f32, y: f32) -> Option<Ctl> {
        let inside = |bx: f32, by: f32, bw: f32, bh: f32| x >= bx && x < bx + bw && y >= by && y < by + bh;
        // a strip also takes touches a little above and below it
        let strip = |s: &[f32; 4]| {
            if self.knobs {
                return (x - s[0] - KNOB_R).hypot(y - s[1] - KNOB_R) <= KNOB_R + 6.0;
            }
            inside(s[0], s[1] - 4.0, s[2], s[3] + 8.0)
        };
        for (i, s) in self.encs.iter().enumerate() {
            if strip(s) {
                return Some(if self.knobs {
                    Ctl::Enc(i)
                } else if x < s[0] + STEP_W {
                    Ctl::Step(i, -1)
                } else if x >= s[0] + s[2] - STEP_W {
                    Ctl::Step(i, 1)
                } else {
                    Ctl::Enc(i)
                });
            }
        }
        if strip(&self.pot) {
            return Some(Ctl::Pot);
        }
        for &(_, id, bx, by, bw, bh) in &self.buttons {
            if inside(bx, by, bw, bh) {
                return Some(Ctl::Btn(id));
            }
        }
        // black keys first: they sit above the white row
        let mut ks: Vec<_> = self.keys.iter().collect();
        ks.sort_by_key(|k| !k.5);
        for &&(id, kx, ky, kw, kh, _) in &ks {
            if inside(kx, ky, kw, kh) {
                return Some(Ctl::Key(id));
            }
        }
        None
    }

    /// The drag that takes MASTER from 0 to full, in logical pixels: the travel of the fader's handle.
    pub fn pot_travel(&self) -> f32 {
        if self.knobs {
            return 256.0;
        }
        self.pot[2] - 12.0 - CAP_W
    }

    /// The width a knob's name has.
    fn cell(&self) -> f32 {
        (self.tray_oct[2] / 2.0 - 6.0).min(self.tray_btn[2] / 2.0 - 6.0)
    }

    /// Velocity of a touch on key `id` at height `y`: 1 at its top, 127 at its bottom.
    pub fn key_vel(&self, id: u8, y: f32) -> u8 {
        self.keys.iter().find(|k| k.0 == id).map_or(100, |&(_, _, ky, _, kh, _)| {
            (1.0 + 126.0 * ((y - ky) / kh).clamp(0.0, 1.0)).round() as u8
        })
    }

    /// The parts that never change: body, trays, bezel, labels.
    pub fn base(&self) -> Vec<u32> {
        panel::canvas(self.w);
        let mut b = vec![panel::ROOM; self.w * H];
        panel::rrect(&mut b, 14.0, 14.0, (self.w - 28) as f32, (H - 28) as f32, 30.0, THEME.body_top, THEME.body_bot);
        let [bx, by, bw, bh] = self.bezel;
        panel::rrect(&mut b, bx, by, bw, bh, 22.0, 0x0e0e10, 0x0b0b0c);
        for (t, r) in [(self.tray_oct, 14.0), (self.tray_btn, 16.0)] {
            panel::rrect(&mut b, t[0], t[1], t[2], t[3], r, THEME.tray, THEME.tray);
        }
        let k = self.tray_keys;
        panel::rrect(&mut b, k[0], k[1], k[2], k[3], 26.0, 0x2f2f33, 0x27272a);
        // PLAY / REC outlined, as on the real panel
        let p = self.play_rec;
        panel::rrect(&mut b, p[0], p[1], p[2], p[3], 10.0, 0x3c6b43, 0x3c6b43);
        panel::rrect(&mut b, p[0] + 2.0, p[1] + 2.0, p[2] - 4.0, p[3] - 4.0, 9.0, THEME.tray, THEME.tray);
        panel::text(&mut b, self.w as f32 / 2.0, 548.0, "FM-1", 1, 0x8c8a85);
        b
    }

    /// All but the FM-1's screen (`Ui::draw_lcd`).
    pub fn draw(&self, buf: &mut [u32], base: &[u32], st: &panel::State, labels: &[Label; 7], caps: &[Cap]) {
        panel::canvas(self.w);
        buf.copy_from_slice(base);
        for (i, s) in self.encs.iter().enumerate() {
            let glow = (st.turning[i] as f32 / 10.0).min(1.0);
            if self.knobs {
                // 18 degrees a click
                panel::knob(buf, s[0] + KNOB_R, s[1] + KNOB_R, KNOB_R, (st.enc_clicks[i] as f32 * 18.0).to_radians(), glow);
            } else {
                strip(buf, s, st.enc_clicks[i], glow);
            }
            let (name, value) = (labels[i].name.as_str(), labels[i].value.as_str());
            let name = if name.is_empty() && labels.iter().all(|l| l.name.is_empty()) { panel::ENCS[i].0 } else { name };
            let cx = s[0] + s[2] / 2.0;
            if self.knobs {
                let both = if value.is_empty() { name.to_owned() } else { format!("{name} {value}") };
                fitted(buf, cx, s[1] - LABEL, if both.len() * 12 > self.cell() as usize { if value.is_empty() { name } else { value } } else { &both }, 2, self.cell(), THEME.silk);
            } else {
                let room = s[2] - 2.0 * STEP_W - 24.0;
                fitted(buf, cx, s[1] + if value.is_empty() { 18.0 } else { 9.0 }, name, 2, room, 0xb9bcc2);
                fitted(buf, cx, s[1] + 29.0, value, 3, room, 0xffe2b0);
            }
        }
        let glow = (st.turning[7] as f32 / 10.0).min(1.0);
        if self.knobs {
            // the pot sweeps 270 degrees
            let angle = (-135.0 + 270.0 * st.pot as f32 / 1023.0).to_radians();
            panel::knob(buf, self.pot[0] + KNOB_R, self.pot[1] + KNOB_R, KNOB_R, angle, glow);
        } else {
            self.fader(buf, st.pot, glow);
        }
        let loud = format!("VOLUME {}%", (st.pot as u32 * 100 + 511) / 1023);
        let up = if self.knobs { -LABEL } else { 9.0 };
        panel::text(buf, self.pot[0] + self.pot[2] / 2.0, self.pot[1] + up, &loud, 2, if self.knobs { THEME.silk } else { 0xb9bcc2 });
        let bright = |f: f32| (f / 0.08).clamp(0.0, 1.0);
        for &(name, id, x, y, w, h) in &self.buttons {
            let down = st.down[id as usize];
            let led = bright(st.leds[id as usize]);
            let tint = if id == 12 { panel::GREEN } else { panel::AMBER };
            let off = if down { 2.0 } else { 0.0 };
            panel::rrect(buf, x + 1.0, y + 3.0, w, h, 9.0, 0x1c1d20, 0x1c1d20);
            let (top, bot) = (panel::mix(THEME.btn_top, tint, led * 0.85), panel::mix(THEME.btn_bot, tint, led * 0.7));
            panel::rrect(buf, x, y + off, w, h, 9.0, top, bot);
            let ink = if led > 0.5 { 0x2a1a03 } else { THEME.btn_ink };
            panel::text(buf, x + w / 2.0, y + h / 2.0 - 7.0 + off, name, 2, ink);
        }
        for &(id, x, y, w, h, _) in &self.keys {
            let down = st.down[id as usize];
            let led = bright(st.leds[id as usize]);
            let off = if down { 3.0 } else { 0.0 };
            panel::rrect(buf, x + 1.0, y + 4.0, w, h, w / 2.0, 0x1a1a1c, 0x1a1a1c);
            let heat = if down { 0.55 } else { led * 0.6 };
            panel::rrect(buf, x, y + off, w, h, w / 2.0, panel::mix(KEY_TOP, panel::AMBER, heat), panel::mix(KEY_BOT, panel::AMBER, heat * 0.8));
            let line = panel::mix(KEY_LINE, 0xffe2b0, if down { 1.0 } else { led });
            let (cx, cy) = (x + w / 2.0, y + h / 2.0 + off);
            match caps.get(id as usize - 14) {
                Some((name, octave)) if !name.is_empty() => {
                    fitted(buf, cx, cy - 7.0, name, 2, w, panel::mix(0xffe2b0, 0xffffff, if down { 1.0 } else { led }));
                    let n = octave.abs();
                    let dy = if *octave > 0 { cy - 20.0 } else { cy + 14.0 };
                    for i in 0..n {
                        panel::rrect(buf, cx - 3.0 + (i as f32 - (n - 1) as f32 / 2.0) * 11.0, dy, 6.0, 6.0, 3.0, 0xffe2b0, 0xffe2b0);
                    }
                }
                _ => panel::rrect(buf, cx - 2.5, y + 18.0 + off, 5.0, h - 36.0, 2.5, line, line),
            }
        }
    }

    /// MASTER: filled up to its handle.
    fn fader(&self, buf: &mut [u32], pot: u16, glow: f32) {
        let [x, y, w, h] = self.pot;
        groove(buf, x, y, w, h, glow);
        let at = self.pot_travel() * pot as f32 / 1023.0;
        let fill = panel::mix(0x8a5a1c, panel::AMBER, 0.4 + 0.6 * glow);
        panel::rrect(buf, x + 6.0, y + 47.0, at + CAP_W / 2.0, 14.0, 7.0, fill, fill);
        panel::rrect(buf, x + 6.0 + at, y + 33.0, CAP_W, h - 39.0, 9.0, 0x8b8f97, 0x5a5e66);
        panel::rrect(buf, x + 6.0 + at + CAP_W / 2.0 - 2.0, y + 41.0, 4.0, h - 55.0, 2.0, 0xeeeae2, 0xeeeae2);
    }
}

/// Centred text, made smaller and then cut to fit `room`.
fn fitted(buf: &mut [u32], cx: f32, y: f32, s: &str, scale: usize, room: f32, ink: u32) {
    let scale = if (s.len() * 6 * scale) as f32 > room { scale.min(2) } else { scale };
    let n = ((room / (6 * scale) as f32) as usize).min(s.len());
    panel::text(buf, cx, y, s.get(..n).unwrap_or(""), scale, ink);
}

/// The dark slot a control slides in; its rim lights up while it moves.
fn groove(buf: &mut [u32], x: f32, y: f32, w: f32, h: f32, glow: f32) {
    let rim = panel::mix(0x2a2b2e, panel::AMBER, glow * 0.8);
    panel::rrect(buf, x, y, w, h, 12.0, rim, rim);
    panel::rrect(buf, x + 3.0, y + 3.0, w - 6.0, h - 6.0, 10.0, 0x232428, 0x2e3034);
}

/// An encoder: -, a ribbon that moves one rib a click, +.
fn strip(buf: &mut [u32], s: &[f32; 4], clicks: i32, glow: f32) {
    let [x, y, w, h] = *s;
    let (tx, tw) = (x + STEP_W + 4.0, w - 2.0 * STEP_W - 8.0);
    groove(buf, tx, y, tw, h, glow);
    // every third rib is bright, so the way it moves can be seen
    let (mid, half) = (tx + tw / 2.0, tw / 2.0 - 12.0);
    let n = (half / RIB) as i32;
    for k in -n..=n {
        let c = if (k - clicks).rem_euclid(3) == 0 { 0xb9bcc2 } else { 0x5d6169 };
        let c = panel::mix(c, 0x2e3034, 0.6 * (k as f32 * RIB / half).abs());
        panel::rrect(buf, mid + k as f32 * RIB - 3.0, y + h - 22.0, 6.0, 12.0, 3.0, c, c);
    }
    for (bx, plus) in [(x, false), (x + w - STEP_W, true)] {
        panel::rrect(buf, bx + 1.0, y + 3.0, STEP_W, h, 12.0, 0x1c1d20, 0x1c1d20);
        panel::rrect(buf, bx, y, STEP_W, h, 12.0, THEME.btn_top, THEME.btn_bot);
        let (cx, cy) = (bx + STEP_W / 2.0, y + h / 2.0);
        panel::rrect(buf, cx - 12.0, cy - 2.5, 24.0, 5.0, 2.0, THEME.btn_ink, THEME.btn_ink);
        if plus {
            panel::rrect(buf, cx - 2.5, cy - 12.0, 5.0, 24.0, 2.0, THEME.btn_ink, THEME.btn_ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: [usize; 5] = [1280, 1500, 1777, 1900, 5000];

    #[test]
    fn width_is_clamped() {
        assert_eq!(Layout::new(100, false).w, MIN_W);
        assert_eq!(Layout::new(5000, true).w, MAX_W);
    }

    #[test]
    fn every_control_hits_at_its_own_centre() {
        for (w, knobs) in WIDTHS.into_iter().flat_map(|w| [(w, false), (w, true)]) {
            let l = Layout::new(w, knobs);
            for (i, &[x, y, sw, h]) in l.encs.iter().enumerate() {
                let cy = y + h / 2.0;
                assert_eq!(l.hit(x + sw / 2.0, cy), Some(Ctl::Enc(i)), "enc {i} at width {w}");
                if knobs {
                    assert_eq!(l.hit(x + 2.0, y + 2.0), None, "knob {i} is round");
                    continue;
                }
                assert_eq!(l.hit(x + STEP_W / 2.0, cy), Some(Ctl::Step(i, -1)), "enc {i} minus at width {w}");
                assert_eq!(l.hit(x + sw - STEP_W / 2.0, cy), Some(Ctl::Step(i, 1)), "enc {i} plus at width {w}");
                assert!(sw - 2.0 * STEP_W >= 150.0, "enc {i}: short ribbon at width {w}");
            }
            let [x, y, pw, h] = l.pot;
            assert_eq!(l.hit(x + pw / 2.0, y + h / 2.0), Some(Ctl::Pot), "pot at width {w}");
            assert_eq!(l.hit(l.menu.0, l.menu.1), None, "the app's menu is on a control at width {w}");
            for &(name, id, x, y, bw, bh) in &l.buttons {
                assert_eq!(l.hit(x + bw / 2.0, y + bh / 2.0), Some(Ctl::Btn(id)), "button {name} at width {w}");
            }
            for &(id, x, y, kw, kh, _) in &l.keys {
                assert_eq!(l.hit(x + kw / 2.0, y + kh / 2.0), Some(Ctl::Key(id)), "key {id} at width {w}");
            }
        }
    }

    #[test]
    fn nothing_overlaps_and_everything_is_on_the_body() {
        for (w, knobs) in WIDTHS.into_iter().flat_map(|w| [(w, false), (w, true)]) {
            let l = Layout::new(w, knobs);
            let mut rects: Vec<(String, f32, f32, f32, f32)> = Vec::new();
            for (i, &[x, y, sw, h]) in l.encs.iter().enumerate() {
                rects.push((format!("enc{i}"), x, y, sw, h));
            }
            rects.push(("pot".into(), l.pot[0], l.pot[1], l.pot[2], l.pot[3]));
            rects.push(("menu".into(), l.menu.0 - 24.0, l.menu.1 - 24.0, 48.0, 48.0));
            for &(n, _, x, y, bw, bh) in &l.buttons {
                rects.push((n.into(), x, y, bw, bh));
            }
            for &(id, x, y, kw, kh, _) in &l.keys {
                rects.push((format!("key{id}"), x, y, kw, kh));
            }
            for (n, x, y, rw, rh) in &rects {
                assert!(*x >= 14.0 && *y >= 14.0 && x + rw <= l.w as f32 - 14.0 && y + rh <= H as f32 - 14.0, "{n} off the body at {w}");
            }
            for i in 0..rects.len() {
                for j in i + 1..rects.len() {
                    let (a, b) = (&rects[i], &rects[j]);
                    let apart = a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1 || a.2 + a.4 <= b.2 || b.2 + b.4 <= a.2;
                    assert!(apart, "{} overlaps {} at width {w}", a.0, b.0);
                }
            }
            // the clusters stay clear of the keyboard tray and the screen's bezel
            for (n, x, y, rw, rh) in &rects {
                if !n.starts_with("key") {
                    assert!(y + rh < l.tray_keys[1], "{n} runs into the keyboard at {w}");
                    let b = l.bezel;
                    assert!(x + rw <= b[0] || *x >= b[0] + b[2], "{n} runs into the screen at {w}");
                }
            }
        }
    }

    #[test]
    fn keyboard_spans_the_body_and_the_screen_is_centred() {
        let l = Layout::new(1777, false);
        let last = l.keys.iter().filter(|k| !k.5).map(|k| k.1 + k.3).fold(0.0, f32::max);
        assert!(last > 1777.0 - 34.0 - 40.0, "keys stop short: {last}");
        assert!((l.bezel[0] + l.bezel[2] / 2.0 - 1777.0 / 2.0).abs() < 20.0, "screen off centre");
    }

    #[test]
    fn key_velocity_runs_from_top_to_bottom() {
        let l = Layout::new(1777, false);
        let (id, _, y, _, h, _) = l.keys.iter().find(|k| !k.5).copied().unwrap();
        assert_eq!(l.key_vel(id, y), 1);
        assert_eq!(l.key_vel(id, y + h), 127);
    }

    #[test]
    fn switching_the_look_moves_only_the_knobs() {
        let (a, b) = (Layout::new(1312, false), Layout::new(1312, true));
        assert_eq!((a.menu, a.bezel, &a.buttons, &a.keys), (b.menu, b.bezel, &b.buttons, &b.keys));
        assert_ne!(a.encs, b.encs);
    }
}

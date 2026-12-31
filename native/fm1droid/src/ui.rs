//! The panel's state and its drawing, on a layout that adapts to the screen (see layout.rs). What the fingers move
//! (`Input`) is apart from the pictures (`Canvas`, `Lcd`), which are drawn on a thread of their own.

use crate::carnatic::{Cap, Label};
use crate::layout::{Layout, H, MAX_W, MIN_W};
use crate::panel;
use std::sync::Arc;

#[derive(Clone)]
pub struct Input {
    pub layout: Arc<Layout>,
    pub down: [bool; 41],
    pub enc_clicks: [i32; 7],
    pub pot: u16,
    /// pictures of glow left: the seven encoders, then the pot
    pub turning: [u32; 8],
    /// something changed since the last picture
    dirty: bool,
}

impl Input {
    pub fn new() -> Self {
        Input { layout: Arc::new(Layout::new(MIN_W, false)), down: [false; 41], enc_clicks: [0; 7], pot: 900, turning: [0; 8], dirty: true }
    }

    /// Re-lay the panel out for a screen `w` logical pixels wide (clamped), with sliders or
    /// knobs; returns the width used.
    pub fn set_layout(&mut self, w: usize, knobs: bool) -> usize {
        let w = w.clamp(MIN_W, MAX_W);
        if (w, knobs) != (self.layout.w, self.layout.knobs) {
            self.layout = Arc::new(Layout::new(w, knobs));
        }
        self.dirty = true;
        w
    }

    pub fn turn(&mut self, i: usize, clicks: i32) {
        self.enc_clicks[i] = self.enc_clicks[i].wrapping_add(clicks);
        self.turning[i] = 10;
        self.dirty = true;
    }

    pub fn set_down(&mut self, id: usize, down: bool) {
        if self.down[id] != down {
            self.down[id] = down;
            self.dirty = true;
        }
    }

    pub fn set_pot(&mut self, v: u16) {
        self.pot = v;
        self.turning[7] = 10;
        self.dirty = true;
    }

    pub fn release_all(&mut self) {
        self.down = [false; 41];
        self.dirty = true;
    }

    pub fn bytes(&self) -> usize {
        self.layout.w * H * 4
    }

    /// The state to draw now; its glow has one picture less from here on.
    pub fn shot(&mut self) -> Input {
        let s = self.clone();
        self.dirty = self.turning.iter().any(|t| *t > 0); // (one more, without the glow)
        for t in self.turning.iter_mut() {
            *t = t.saturating_sub(1);
        }
        s
    }
}

#[derive(Default)]
pub struct Canvas {
    layout: Option<Arc<Layout>>,
    base: Vec<u32>,
    buf: Vec<u32>,
    leds: [f32; 32],
    leds_rest: [f32; 9],
    labels: [Label; 7],
    caps: Vec<Cap>,
}

impl Canvas {
    /// Draw the panel (all but the screen) into `out` as RGBA bytes (width * 820 * 4), the order of an ARGB_8888
    /// Bitmap's buffer. Returns false (and leaves `out` alone) when nothing changed since the last picture.
    pub fn draw(&mut self, s: &Input, leds: &[f32; 41], labels: &[Label; 7], caps: &[Cap], out: &mut [u8]) -> bool {
        let new_layout = !self.layout.as_ref().is_some_and(|l| Arc::ptr_eq(l, &s.layout));
        if new_layout {
            self.base = s.layout.base();
            self.buf = vec![0; self.base.len()];
            self.layout = Some(s.layout.clone());
        }
        let same = self.leds[..] == leds[..32] && self.leds_rest[..] == leds[32..] && self.labels == *labels && self.caps == caps;
        if same && !s.dirty && !new_layout {
            return false;
        }
        self.leds.copy_from_slice(&leds[..32]);
        self.leds_rest.copy_from_slice(&leds[32..]);
        if !same {
            self.labels = labels.clone();
            self.caps = caps.to_vec();
        }
        let st = panel::State { lcd: &[], enc_clicks: &s.enc_clicks, pot: s.pot, down: &s.down, leds, turning: &s.turning };
        s.layout.draw(&mut self.buf, &self.base, &st, labels, caps);
        for (px, o) in self.buf.iter().zip(out.chunks_exact_mut(4)) {
            o.copy_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, *px as u8, 255]);
        }
        true
    }
}

#[derive(Default)]
pub struct Lcd {
    last: Vec<u16>,
}

impl Lcd {
    /// The FM-1's screen, each pixel 2 x 2 (480 x 480 RGBA). False when it has not changed. Apart from the panel,
    /// which stands still while the screen moves: redrawing it all for each picture took most of a frame.
    pub fn draw(&mut self, lcd: &[u16], out: &mut [u8]) -> bool {
        if self.last == lcd {
            return false;
        }
        self.last.clear();
        self.last.extend_from_slice(lcd);
        for (row, pair) in lcd.chunks_exact(240).zip(out.chunks_exact_mut(2 * 480 * 4)) {
            let (a, b) = pair.split_at_mut(480 * 4);
            for (&p, o) in row.iter().zip(a.chunks_exact_mut(8)) {
                let p = p as u32;
                let px = [((p >> 11) * 255 / 31) as u8, ((p >> 5 & 63) * 255 / 63) as u8, ((p & 31) * 255 / 31) as u8, 255];
                o[..4].copy_from_slice(&px);
                o[4..].copy_from_slice(&px);
            }
            b.copy_from_slice(a);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: [f32; 41] = [0.0; 41];

    fn none() -> [Label; 7] {
        Default::default()
    }

    #[test]
    fn the_screen_is_drawn_only_when_it_changes() {
        let mut ui = Lcd::default();
        let mut lcd = vec![0xF800u16; 240 * 240]; // pure red in RGB565
        lcd[1] = 0x07E0;
        let mut out = vec![0u8; 480 * 480 * 4];
        assert!(ui.draw(&lcd, &mut out));
        assert_eq!((&out[..4], &out[(480 + 1) * 4..][..4], &out[2 * 4..][..4]), (&[255, 0, 0, 255][..], &[255, 0, 0, 255][..], &[0, 255, 0, 255][..]));
        assert_eq!(out[out.len() - 4..], [255, 0, 0, 255]);
        assert!(!ui.draw(&lcd, &mut out));
        lcd[9] = 0;
        assert!(ui.draw(&lcd, &mut out));
    }

    #[test]
    fn the_panel_is_drawn_for_every_change_and_only_then() {
        let (mut input, mut c) = (Input::new(), Canvas::default());
        let mut out = vec![0u8; input.bytes()];
        let mut l = none();
        let mut pic = |i: &mut Input, leds: &[f32; 41], l: &[Label; 7], caps: &[Cap]| c.draw(&i.shot(), leds, l, caps, &mut out).then(|| out.clone());
        let mut last = pic(&mut input, &DARK, &l, &[]).expect("the first picture");
        assert_eq!(pic(&mut input, &DARK, &l, &[]), None, "drawn for nothing");
        l[1] = Label { name: "RAGA".into(), value: "MOHANAM".into(), options: 154 };
        let mut lit = DARK;
        lit[12] = 1.0;
        let caps = vec![("Sa".to_string(), 1); 27];
        for (leds, caps) in [(&DARK, &[][..]), (&lit, &[][..]), (&lit, &caps[..])] {
            let now = pic(&mut input, leds, &l, caps).expect("a change");
            assert!(now != last, "the change does not show");
            last = now;
            assert_eq!(pic(&mut input, leds, &l, caps), None);
        }
        input.set_down(20, true);
        assert!(pic(&mut input, &lit, &l, &caps).expect("a key down") != last);
        input.set_layout(1312, true);
        // (another size: the caller makes a new buffer)
        let mut out = vec![0u8; input.bytes()];
        assert!(c.draw(&input.shot(), &lit, &l, &caps, &mut out));
    }

    #[test]
    fn a_turned_control_glows_and_then_rests() {
        let (mut input, mut c) = (Input::new(), Canvas::default());
        let mut out = vec![0u8; input.bytes()];
        c.draw(&input.shot(), &DARK, &none(), &[], &mut out);
        input.turn(2, 1);
        input.set_pot(500);
        let mut n = 0;
        while c.draw(&input.shot(), &DARK, &none(), &[], &mut out) {
            n += 1;
            assert!(n < 100, "it never rests");
        }
        assert!(n >= 10, "the glow was cut short ({n})");
        assert_eq!((input.enc_clicks[2], input.pot), (1, 500));
    }

    #[test]
    fn everything_lets_go() {
        let mut input = Input::new();
        input.set_down(3, true);
        input.release_all();
        assert!(input.down.iter().all(|d| !d));
    }
}

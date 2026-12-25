//! FM1 Carnatic compiled for this device (core/fm1_native.h): no emulator between it and the CPU.
//! The C library is one instance without locks, so everything goes through the engine thread, which
//! owns the only `Carnatic` (`power_on` replaces the one before).

use std::ffi::{c_char, c_int, CStr};

pub const FLASH: usize = 1 << 20;
/// A backup's size (core/fm1_native.h, FM1_SAVE_SIZE).
pub const SAVE: usize = 4 + 14 * 4096;

/// A control of the panel moved, by the FM-1's matrix numbers.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// OCT- OCT+, the twelve buttons (2..14), the keys (14..41)
    Key { id: u8, down: bool },
    Enc { enc: u8, clicks: i32 },
    /// 0..1023
    Master(u16),
    /// every key and button let go
    Release,
}
const BLOCK: usize = 256;
/// `panel::ENCS` index -> the library's encoder: SELECT, PRESETS, ALGORITHM, KNOB1..4
const ENC: [c_int; 7] = [0, 2, 1, 3, 4, 5, 6];
/// the matrix's encoder number (`Action::Enc`) -> the library's
const MATRIX_ENC: [c_int; 7] = [0, 1, 3, 4, 5, 6, 2];

#[repr(C)]
struct Status {
    playing: c_int,
    swara_key: c_int,
    akshara: c_int,
    aksharas: c_int,
}

extern "C" {
    fn fm1_flash() -> *mut u8;
    fn fm1_flash_rev() -> u32;
    fn fm1_boot(random: u32);
    fn fm1_button(b: c_int, down: c_int);
    fn fm1_key(k: c_int, down: c_int);
    fn fm1_turn(enc: c_int, clicks: c_int);
    fn fm1_master(knob: c_int);
    fn fm1_release_all();
    fn fm1_save(out: *mut u8);
    fn fm1_load(bytes: *const u8, len: usize) -> c_int;
    fn fm1_run(lr: *mut f32);
    fn fm1_screen() -> *const u16;
    fn fm1_lit_buttons() -> u32;
    fn fm1_lit_keys() -> u32;
    fn fm1_enc_label(enc: c_int, name: *mut c_char, value: *mut c_char);
    fn fm1_key_label(k: c_int, text: *mut c_char, octave: *mut c_int);
    fn fm1_enc_options(enc: c_int, chosen: *mut c_int) -> c_int;
    fn fm1_enc_option(enc: c_int, j: c_int, text: *mut c_char);
}

/// What an encoder does now: its name, its value ("" when the FM-1's screen shows it), and how many
/// choices it picks from (0: not a list).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Label {
    pub name: String,
    pub value: String,
    pub options: usize,
}

/// What a key plays: a swara and the dots over (+) or under (-) it, or a phrase. "" nothing.
pub type Cap = (String, i32);

pub struct Carnatic {
    frames: u64,
}

fn text(b: &[c_char]) -> String {
    // SAFETY: the library ends every text within its buffer, and the buffers start as zeros
    unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned()
}

impl Carnatic {
    /// `sectors`: a save (flashrec). The emulated firmware's saves are the same sectors.
    pub fn power_on(sectors: &[(u32, Vec<u8>)], random: u32) -> Carnatic {
        // SAFETY: the engine thread is the only caller (see the head of this file)
        let nor = unsafe { std::slice::from_raw_parts_mut(fm1_flash(), FLASH) };
        nor.fill(0xFF);
        for (at, data) in sectors {
            nor[*at as usize..*at as usize + data.len()].copy_from_slice(data);
        }
        unsafe { fm1_boot(random) };
        Carnatic { frames: 0 }
    }

    /// Every setting, as one file that any device takes.
    pub fn backup(&self) -> Vec<u8> {
        let mut out = vec![0; SAVE];
        unsafe { fm1_save(out.as_mut_ptr()) };
        out
    }

    /// Start afresh with a backup's settings; false (and nothing changed) when `bytes` are not one.
    pub fn restore(&mut self, bytes: &[u8], random: u32) -> bool {
        // SAFETY: fm1_load takes any bytes, `len` of them (core/test/fuzz_test.c)
        let ok = unsafe { fm1_load(bytes.as_ptr(), bytes.len()) } != 0;
        if ok {
            unsafe { fm1_boot(random) };
        }
        ok
    }

    pub fn flash(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(fm1_flash(), FLASH) }
    }

    pub fn flash_rev(&self) -> u32 {
        unsafe { fm1_flash_rev() }
    }

    pub fn ms(&self) -> u64 {
        self.frames * 10 / 441
    }

    pub fn apply(&mut self, a: &Action) {
        unsafe {
            match *a {
                // the matrix: OCT- OCT+ then the twelve buttons, then the keys
                Action::Key { id, down } if id < 14 => fm1_button((id as c_int + 12) % 14, down as c_int),
                Action::Key { id, down } => fm1_key(id as c_int - 14, down as c_int),
                Action::Enc { enc, clicks } => fm1_turn(MATRIX_ENC[enc as usize % 7], clicks),
                Action::Master(knob) => fm1_master(knob as c_int),
                Action::Release => fm1_release_all(),
            }
        }
    }

    pub fn run(&mut self, mut out: impl FnMut([f32; 2])) {
        let mut b = [0f32; 2 * BLOCK];
        unsafe { fm1_run(b.as_mut_ptr()) };
        self.frames += BLOCK as u64;
        b.chunks_exact(2).for_each(|f| out([f[0], f[1]]));
    }

    pub fn screen(&self, lcd: &mut [u16]) {
        lcd.copy_from_slice(unsafe { std::slice::from_raw_parts(fm1_screen(), 240 * 240) });
    }

    pub fn leds(&self) -> [f32; 41] {
        let (b, k) = unsafe { (fm1_lit_buttons(), fm1_lit_keys()) };
        std::array::from_fn(|id| if id < 14 { b >> ((id + 12) % 14) & 1 } else { k >> (id - 14) & 1 } as f32)
    }

    pub fn labels(&self) -> [Label; 7] {
        std::array::from_fn(|i| {
            let (mut n, mut v, mut at) = ([0; 16], [0; 32], 0);
            unsafe { fm1_enc_label(ENC[i], n.as_mut_ptr(), v.as_mut_ptr()) };
            let options = unsafe { fm1_enc_options(ENC[i], &mut at) } as usize;
            Label { name: text(&n), value: text(&v), options }
        })
    }

    /// The 27 keys, from the lowest.
    pub fn caps(&self) -> Vec<Cap> {
        let one = |k| {
            let (mut t, mut octave) = ([0; 16], 0);
            unsafe { fm1_key_label(k, t.as_mut_ptr(), &mut octave) };
            (text(&t).replace("PHRASE ", "P"), if octave == 9 { 0 } else { octave })
        };
        (0..27).map(one).collect()
    }

    /// Encoder i's choices and the chosen one.
    pub fn options(&self, i: usize) -> (Vec<String>, usize) {
        let mut at = 0;
        let n = unsafe { fm1_enc_options(ENC[i], &mut at) };
        let one = |j| {
            let mut t = [0; 32];
            unsafe { fm1_enc_option(ENC[i], j, t.as_mut_ptr()) };
            text(&t)
        };
        ((0..n).map(one).collect(), at as usize)
    }

    /// Choice j of encoder i, by turning it there; only if it still reads `text` (the page may have changed meanwhile).
    pub fn choose(&mut self, i: usize, j: usize, text: &str) {
        let (list, at) = self.options(i);
        if list.get(j).is_some_and(|t| t == text) {
            unsafe { fm1_turn(ENC[i], j as c_int - at as c_int) };
        }
    }

    pub fn playing(&self) -> bool {
        extern "C" {
            fn fm1_status(s: *mut Status);
        }
        let mut s = Status { playing: 0, swara_key: 0, akshara: 0, aksharas: 0 };
        unsafe { fm1_status(&mut s) };
        s.playing != 0
    }
}

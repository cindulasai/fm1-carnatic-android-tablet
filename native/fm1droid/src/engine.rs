//! The instrument on a thread of its own, a little ahead of the audio callback. Input comes in as commands; the
//! panel's view goes out through a mutex, the sound through a lock-free ring.

use crate::carnatic::{Action, Cap, Carnatic, Label, FLASH};
use crate::flashrec;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const RATE: u32 = 44_100;

pub enum Cmd {
    /// Power on with a save (flashrec records; empty: none).
    Boot { saved: Vec<u8>, reply: mpsc::Sender<Result<(), String>> },
    Act(Action),
    /// The save as it is now (flashrec records).
    Flash { reply: mpsc::Sender<Vec<u8>> },
    /// Every setting as one file, and back.
    Backup { reply: mpsc::Sender<Vec<u8>> },
    Restore { bytes: Vec<u8>, reply: mpsc::Sender<bool> },
    /// An encoder's choices and the chosen one.
    Options { enc: usize, reply: mpsc::Sender<(Vec<String>, usize)> },
    Choose { enc: usize, option: usize, text: String },
    /// Frames to keep in the ring.
    Lead(usize),
    Pause(bool),
    Quit,
}

pub struct View {
    pub lcd: Vec<u16>,
    pub leds: [f32; 41],
    /// what each encoder does now
    pub labels: [Label; 7],
    /// what each key plays
    pub caps: Vec<Cap>,
}

pub struct Shared {
    pub view: Mutex<View>,
    pub booted: AtomicBool,
    pub playing: AtomicBool,
    /// moves when the instrument saves something
    pub flash_rev: AtomicI32,
    /// time spent making sound over the time it lasts, in thousandths
    pub load: AtomicU32,
    /// frames the audio callback found missing
    pub starved: AtomicU64,
    /// the least the audio callback found in the ring since someone last asked (u32::MAX = no callback yet)
    pub fill_min: AtomicU32,
}

impl Shared {
    pub fn new() -> Self {
        Shared {
            view: Mutex::new(View { lcd: vec![0; 240 * 240], leds: [0.0; 41], labels: Default::default(), caps: Vec::new() }),
            booted: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            flash_rev: AtomicI32::new(0),
            load: AtomicU32::new(0),
            starved: AtomicU64::new(0),
            fill_min: AtomicU32::new(u32::MAX),
        }
    }
}

fn random() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos())
}

/// The engine feeds the audio callback: it gets the priority Android gives audio threads.
#[cfg(target_os = "android")]
fn raise_priority() {
    extern "C" {
        fn setpriority(which: i32, who: u32, prio: i32) -> i32;
    }
    // PRIO_PROCESS (0) with who = 0 is the calling thread on Linux; -19 is THREAD_PRIORITY_URGENT_AUDIO
    unsafe {
        setpriority(0, 0, -19);
    }
}

#[cfg(not(target_os = "android"))]
fn raise_priority() {}

pub fn run(shared: Arc<Shared>, cmds: mpsc::Receiver<Cmd>, mut out: rtrb::Producer<[f32; 2]>) {
    raise_priority();
    let mut m: Option<Carnatic> = None;
    let (mut lead, mut paused) = (768usize, false);
    let mut last_view = Instant::now();
    let (mut load_t, mut busy, mut made) = (Instant::now(), Duration::ZERO, 0u32);
    loop {
        loop {
            match cmds.try_recv() {
                Ok(Cmd::Boot { saved, reply }) => {
                    let _ = reply.send(flashrec::parse(&saved, FLASH).map(|sectors| {
                        m = Some(Carnatic::power_on(&sectors, random()));
                        shared.booted.store(true, Ordering::Release);
                    }));
                }
                Ok(Cmd::Act(a)) => {
                    if let Some(m) = m.as_mut() {
                        m.apply(&a);
                    }
                }
                Ok(Cmd::Flash { reply }) => {
                    let _ = reply.send(m.as_ref().map_or(Vec::new(), |m| flashrec::diff(m.flash(), &vec![0xFF; FLASH])));
                }
                Ok(Cmd::Backup { reply }) => {
                    let _ = reply.send(m.as_ref().map_or(Vec::new(), |m| m.backup()));
                }
                Ok(Cmd::Restore { bytes, reply }) => {
                    let _ = reply.send(m.as_mut().is_some_and(|m| m.restore(&bytes, random())));
                }
                Ok(Cmd::Options { enc, reply }) => {
                    let _ = reply.send(match &m {
                        Some(m) if enc < 7 => m.options(enc),
                        _ => Default::default(),
                    });
                }
                Ok(Cmd::Choose { enc, option, text }) => {
                    if let (Some(m), true) = (m.as_mut(), enc < 7) {
                        m.choose(enc, option, &text);
                    }
                }
                Ok(Cmd::Lead(n)) => lead = n.clamp(64, 4096),
                Ok(Cmd::Pause(p)) => paused = p,
                Ok(Cmd::Quit) | Err(mpsc::TryRecvError::Disconnected) => return,
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        let Some(m) = m.as_mut().filter(|_| !paused) else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        if out.buffer().capacity() - out.slots() >= lead {
            std::thread::sleep(Duration::from_micros(500));
        } else {
            let t0 = Instant::now();
            m.run(|f| {
                let _ = out.push(f);
                made += 1;
            });
            busy += t0.elapsed();
        }
        if last_view.elapsed() >= Duration::from_millis(16) {
            last_view = Instant::now();
            // made ready before the lock: the panel's thread never waits for the instrument
            let (leds, labels, caps) = (m.leds(), m.labels(), m.caps());
            shared.playing.store(m.playing(), Ordering::Relaxed);
            shared.flash_rev.store(m.flash_rev() as i32, Ordering::Relaxed);
            let mut v = shared.view.lock().unwrap();
            m.screen(&mut v.lcd);
            (v.leds, v.labels, v.caps) = (leds, labels, caps);
        }
        if load_t.elapsed() >= Duration::from_secs(1) {
            let lasts = made as f32 / RATE as f32;
            if made > 0 {
                shared.load.store((busy.as_secs_f32() / lasts * 1000.0) as u32, Ordering::Relaxed);
            }
            (load_t, busy, made) = (Instant::now(), Duration::ZERO, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> (mpsc::Sender<Cmd>, Arc<Shared>, rtrb::Consumer<[f32; 2]>) {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared::new());
        let (prod, cons) = rtrb::RingBuffer::new(8192);
        let s = shared.clone();
        std::thread::spawn(move || run(s, rx, prod));
        (tx, shared, cons)
    }

    fn ask<T>(tx: &mpsc::Sender<Cmd>, cmd: impl FnOnce(mpsc::Sender<T>) -> Cmd) -> T {
        let (reply, got) = mpsc::channel();
        tx.send(cmd(reply)).unwrap();
        got.recv_timeout(Duration::from_secs(5)).expect("a reply")
    }

    /// Take `frames` frames as fast as they are made; returns the peak level.
    fn drain(cons: &mut rtrb::Consumer<[f32; 2]>, frames: usize) -> f32 {
        let (mut got, mut peak, t0) = (0, 0f32, Instant::now());
        while got < frames {
            assert!(t0.elapsed() < Duration::from_secs(60), "too slow: {got}/{frames}");
            match cons.pop() {
                Ok(f) => {
                    got += 1;
                    peak = peak.max(f[0].abs()).max(f[1].abs());
                }
                Err(_) => std::thread::sleep(Duration::from_micros(200)),
            }
        }
        peak
    }

    #[test]
    fn the_audio_callback_records_the_least_fill() {
        let shared = Shared::new();
        let (mut prod, cons) = rtrb::RingBuffer::new(64);
        for _ in 0..10 {
            prod.push([0.0f32; 2]).unwrap();
        }
        let sink = Mutex::new(crate::app::AudioSink { rx: cons, rs: crate::resample::Resampler::new(RATE, RATE) });
        let mut out = [0.0f32; 8]; // 4 frames
        crate::app::App::fill(&sink, &shared, &mut out);
        assert_eq!(shared.fill_min.load(Ordering::Relaxed), 6);
        crate::app::App::fill(&sink, &shared, &mut out);
        assert_eq!(shared.fill_min.load(Ordering::Relaxed), 2);
    }

    /// The library is one instance per process: the tests on it are one test.
    #[test]
    fn it_plays_names_its_controls_and_keeps_its_settings() {
        let (tx, shared, mut cons) = start();
        let boot = |saved: Vec<u8>| ask(&tx, |reply| Cmd::Boot { saved, reply });
        assert!(boot(vec![1, 2, 3]).is_err(), "a broken save was taken");
        assert!(!shared.booted.load(Ordering::Relaxed));
        boot(vec![]).unwrap();
        drain(&mut cons, RATE as usize / 2);
        let label = |i: usize| shared.view.lock().unwrap().labels[i].clone();
        assert_eq!((label(1).name.as_str(), label(1).options), ("RAGA", 151));
        assert_eq!([0, 2, 3, 4, 5, 6].map(|i| label(i).name), ["STAGE", "TALA", "KALAM", "GAMAKA", "SRUTI", "LEAD"]);
        assert!(shared.view.lock().unwrap().lcd.iter().any(|&p| p != 0), "the screen stayed black");
        assert!(shared.view.lock().unwrap().caps.iter().any(|c| c.0 == "Sa"), "no Sa on the keys");

        // pick a raga from its list; a choice that no longer reads the same is let be
        let (list, _) = ask(&tx, |reply| Cmd::Options { enc: 1, reply });
        let mohanam = list.iter().position(|r| r == "MOHANAM").expect("MOHANAM");
        tx.send(Cmd::Choose { enc: 1, option: mohanam, text: "MOHANAM".into() }).unwrap();
        drain(&mut cons, RATE as usize / 2);
        assert_eq!(label(1).value, "MOHANAM");
        tx.send(Cmd::Choose { enc: 1, option: 3, text: "SOMETHING ELSE".into() }).unwrap();
        tx.send(Cmd::Choose { enc: 1, option: 9999, text: "MOHANAM".into() }).unwrap();
        tx.send(Cmd::Choose { enc: 99, option: 0, text: "MOHANAM".into() }).unwrap();
        drain(&mut cons, RATE as usize / 2);
        assert_eq!(label(1).value, "MOHANAM");

        // PLAY (matrix id 12), pressed and let go at once
        let tap = |id| for down in [true, false] { tx.send(Cmd::Act(Action::Key { id, down })).unwrap() };
        tap(12);
        let peak = drain(&mut cons, RATE as usize * 8);
        assert!(peak > 0.02, "no music (peak {peak})");
        assert!(shared.playing.load(Ordering::Relaxed) && shared.view.lock().unwrap().leds[12] > 0.5, "PLAY is not lit");

        // one click of each encoder by its matrix number, as the panel sends it
        let before: Vec<_> = (0..7).map(|i| label(i).value).collect();
        for e in &crate::panel::ENCS {
            tx.send(Cmd::Act(Action::Enc { enc: e.1, clicks: 1 })).unwrap();
        }
        drain(&mut cons, RATE as usize / 2);
        for i in 0..7 {
            assert_ne!(label(i).value, before[i], "{} did not turn", label(i).name);
        }

        // SAVE (id 9): the save on a new power-on, then a backup over changed knobs, give the same knobs
        let rev = shared.flash_rev.load(Ordering::Relaxed);
        tap(9);
        drain(&mut cons, RATE as usize / 2);
        assert_ne!(shared.flash_rev.load(Ordering::Relaxed), rev, "nothing saved");
        let kept: Vec<_> = (0..7).map(|i| label(i).value).collect();
        let values = || (0..7).map(|i| label(i).value).collect::<Vec<_>>();
        let (save, backup) = (ask(&tx, |reply| Cmd::Flash { reply }), ask(&tx, |reply| Cmd::Backup { reply }));
        assert_eq!(backup.len(), crate::carnatic::SAVE);
        boot(vec![]).unwrap();
        boot(save).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        drain(&mut cons, RATE as usize);
        assert_eq!(values(), kept);
        tx.send(Cmd::Act(Action::Enc { enc: 0, clicks: 2 })).unwrap();
        tx.send(Cmd::Act(Action::Enc { enc: 3, clicks: 9 })).unwrap();
        drain(&mut cons, RATE as usize);
        assert_ne!(values(), kept);
        for bad in [vec![], vec![0; 9], backup[1..].to_vec(), vec![0; crate::carnatic::SAVE]] {
            assert!(!ask(&tx, |reply| Cmd::Restore { bytes: bad, reply }), "not a backup, but taken");
        }
        assert!(ask(&tx, |reply| Cmd::Restore { bytes: backup, reply }));
        drain(&mut cons, RATE as usize);
        assert_eq!(values(), kept);
    }
}

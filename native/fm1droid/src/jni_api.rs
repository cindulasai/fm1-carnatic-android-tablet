//! JNI for com.criapix.fm1droid.Native.

use crate::aaudio::{self, Stream};
use crate::app::app;
use crate::carnatic::Action;
use crate::engine::Cmd;
use crate::layout::Ctl;
use crate::panel;
use jni::objects::{JByteArray, JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jlong, jstring};
use jni::JNIEnv;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

static STREAM: Mutex<Option<Stream>> = Mutex::new(None);

fn bytes(env: &JNIEnv, a: &JByteArray) -> Vec<u8> {
    env.convert_byte_array(a).unwrap_or_default()
}

fn jstr(env: &JNIEnv, s: String) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Power on with a save (empty: none). False when the save is broken.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_boot<'l>(env: JNIEnv<'l>, _c: JClass<'l>, saved: JByteArray<'l>) -> jboolean {
    let saved = bytes(&env, &saved);
    app().ask(|reply| Cmd::Boot { saved, reply }).is_some_and(|r| r.is_ok()) as jboolean
}

/// The device's sample rate, or a negative number when the stream did not open.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_audioStart(_env: JNIEnv, _c: JClass) -> jint {
    let mut slot = STREAM.lock().unwrap();
    *slot = None;
    match Stream::open(app().sink.clone(), app().shared.clone()) {
        Ok(s) => {
            let rate = s.rate;
            *slot = Some(s);
            app().send(Cmd::Pause(false));
            rate
        }
        Err(_) => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_audioStop(_env: JNIEnv, _c: JClass) {
    *STREAM.lock().unwrap() = None;
    app().send(Cmd::Pause(true));
}

#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_audioLost(_env: JNIEnv, _c: JClass) -> jboolean {
    aaudio::LOST.load(Ordering::Relaxed) as jboolean
}

/// [rate, burst, buffer frames, performance mode, underruns, output latency (µs, -1 unknown),
/// least ring fill since the last call (frames at 44.1 kHz, -1 unknown)]; null with no stream.
/// Calling it is also the stream's tuning step: once a second.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_audioInfo(env: JNIEnv, _c: JClass) -> jni::sys::jintArray {
    let Some(info) = STREAM.lock().unwrap().as_mut().map(|s| s.info()) else { return std::ptr::null_mut() };
    let least = app().shared.fill_min.swap(u32::MAX, Ordering::Relaxed);
    let all = [info[0], info[1], info[2], info[3], info[4], info[5], if least == u32::MAX { -1 } else { least as jint }];
    match env.new_int_array(all.len() as jint) {
        Ok(a) => {
            let _ = env.set_int_array_region(&a, 0, &all);
            a.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

/// Time spent making sound over the time it lasts: 1 would be all there is.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_load(_env: JNIEnv, _c: JClass) -> jfloat {
    app().shared.load.load(Ordering::Relaxed) as f32 / 1000.0
}

#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_starved(_env: JNIEnv, _c: JClass) -> jlong {
    app().shared.starved.load(Ordering::Relaxed) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_playing(_env: JNIEnv, _c: JClass) -> jboolean {
    app().shared.playing.load(Ordering::Relaxed) as jboolean
}

/// Moves when the instrument saves something.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_flashRev(_env: JNIEnv, _c: JClass) -> jint {
    app().shared.flash_rev.load(Ordering::Relaxed)
}

fn answer(env: &JNIEnv, bytes: Option<Vec<u8>>) -> jbyteArray {
    let some = bytes.filter(|b| !b.is_empty());
    some.and_then(|b| env.byte_array_from_slice(&b).ok()).map_or(std::ptr::null_mut(), |a| a.into_raw())
}

/// The save as it is now, for the next `boot`; null when there is none.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_flashSnapshot(env: JNIEnv, _c: JClass) -> jbyteArray {
    answer(&env, app().ask(|reply| Cmd::Flash { reply }))
}

/// Every setting as one file.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_backup(env: JNIEnv, _c: JClass) -> jbyteArray {
    answer(&env, app().ask(|reply| Cmd::Backup { reply }))
}

/// Start afresh with a backup; false (and nothing changed) when the bytes are not one.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_restore<'l>(env: JNIEnv<'l>, _c: JClass<'l>, data: JByteArray<'l>) -> jboolean {
    let bytes = bytes(&env, &data);
    app().ask(|reply| Cmd::Restore { bytes, reply }).unwrap_or(false) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_setLead(_env: JNIEnv, _c: JClass, frames: jint) {
    app().send(Cmd::Lead(frames.max(0) as usize));
}

/// A key or button (matrix id 0..40) down / up.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_key(_env: JNIEnv, _c: JClass, id: jint, down: jboolean) {
    if !(0..41).contains(&id) {
        return;
    }
    let down = down != 0;
    app().input.lock().unwrap().set_down(id as usize, down);
    app().send(Cmd::Act(Action::Key { id: id as u8, down }));
}

/// Turn panel encoder `i` (index into panel::ENCS) by `clicks` (+ = clockwise).
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_enc(_env: JNIEnv, _c: JClass, i: jint, clicks: jint) {
    let Some(e) = panel::ENCS.get(i as usize) else { return };
    let clicks = clicks.clamp(-500, 500);
    app().input.lock().unwrap().turn(i as usize, clicks);
    app().send(Cmd::Act(Action::Enc { enc: e.1, clicks }));
}

/// The MASTER pot, 0..1023.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_pot(_env: JNIEnv, _c: JClass, v: jint) {
    let v = v.clamp(0, 1023) as u16;
    app().input.lock().unwrap().set_pot(v);
    app().send(Cmd::Act(Action::Master(v)));
}

/// Where MASTER is, 0..1023.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_potNow(_env: JNIEnv, _c: JClass) -> jint {
    app().input.lock().unwrap().pot as jint
}

/// Every key and button let go.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_releaseAll(_env: JNIEnv, _c: JClass) {
    app().input.lock().unwrap().release_all();
    app().send(Cmd::Act(Action::Release));
}

/// What is at panel point (x, y): -1 nothing, 0..6 an encoder's ribbon or knob, 7 the pot, 10 + i / 20 + i
/// encoder i's - / + button, 100 + id a button or key.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_hit(_env: JNIEnv, _c: JClass, x: jfloat, y: jfloat) -> jint {
    match app().input.lock().unwrap().layout.hit(x, y) {
        Some(Ctl::Enc(i)) => i as jint,
        Some(Ctl::Pot) => 7,
        Some(Ctl::Step(i, d)) => (if d < 0 { 10 } else { 20 }) + i as jint,
        Some(Ctl::Btn(id)) | Some(Ctl::Key(id)) => 100 + id as jint,
        None => -1,
    }
}

/// The velocity of a touch on key `id` at panel height `y` (1 at its top .. 127 at its bottom).
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_keyVel(_env: JNIEnv, _c: JClass, id: jint, y: jfloat) -> jint {
    app().input.lock().unwrap().layout.key_vel(id as u8, y) as jint
}

/// Lay the panel out `width` logical pixels wide (it is 820 tall), with sliders or round knobs:
/// returns the width used, to size the bitmap with.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_setLayout(_env: JNIEnv, _c: JClass, width: jint, knobs: jboolean) -> jint {
    app().input.lock().unwrap().set_layout(width.max(0) as usize, knobs != 0) as jint
}

/// The drag that takes MASTER from 0 to full, in logical panel pixels.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_potTravel(_env: JNIEnv, _c: JClass) -> jfloat {
    app().input.lock().unwrap().layout.pot_travel()
}

/// The free spot for the app's floating menu button and the FM-1's screen's corner, in logical panel pixels:
/// [x, y, screen x, screen y] (the screen is 480 x 480).
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_menuPos(env: JNIEnv, _c: JClass) -> jni::sys::jfloatArray {
    let ((x, y), (lx, ly)) = {
        let ui = app().input.lock().unwrap();
        (ui.layout.menu, ui.layout.lcd)
    };
    match env.new_float_array(4) {
        Ok(a) => {
            let _ = env.set_float_array_region(&a, 0, &[x, y, lx.floor(), ly.floor()]);
            a.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

/// A direct ByteBuffer's bytes when it has exactly `n` of them.
///
/// SAFETY: the caller of the JNI function owns the buffer and leaves it alone for the call.
unsafe fn pixels<'a>(env: &JNIEnv, buf: &JByteBuffer, n: usize) -> Option<&'a mut [u8]> {
    let (ptr, cap) = (env.get_direct_buffer_address(buf).ok()?, env.get_direct_buffer_capacity(buf).ok()?);
    (cap == n && !ptr.is_null()).then(|| std::slice::from_raw_parts_mut(ptr, n))
}

/// Draw the panel into a direct ByteBuffer of (logical width) * 820 * 4 bytes (RGBA).
/// True when the buffer was rewritten, false when nothing changed (or the buffer is of another width).
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_draw<'l>(env: JNIEnv<'l>, _c: JClass<'l>, buf: JByteBuffer<'l>) -> jboolean {
    let mut canvas = app().canvas.lock().unwrap();
    let (out, shot) = {
        let mut input = app().input.lock().unwrap();
        let Some(out) = (unsafe { pixels(&env, &buf, input.bytes()) }) else { return 0 };
        (out, input.shot())
    };
    let (leds, labels, caps) = {
        let v = app().shared.view.lock().unwrap();
        (v.leds, v.labels.clone(), v.caps.clone())
    };
    canvas.draw(&shot, &leds, &labels, &caps, out) as jboolean
}

/// The FM-1's screen into a direct ByteBuffer of 480 * 480 * 4 bytes (RGBA). False when it has not changed.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_drawLcd<'l>(env: JNIEnv<'l>, _c: JClass<'l>, buf: JByteBuffer<'l>) -> jboolean {
    let Some(out) = (unsafe { pixels(&env, &buf, 480 * 480 * 4) }) else { return 0 };
    let lcd = app().shared.view.lock().unwrap().lcd.clone();
    app().lcd.lock().unwrap().draw(&lcd, out) as jboolean
}

/// Encoder i's choices, one a line, after a first line with the chosen one's number; "" when it is not a list now.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_options(env: JNIEnv, _c: JClass, i: jint) -> jstring {
    let (list, at) = app().ask(|reply| Cmd::Options { enc: i as usize, reply }).unwrap_or_default();
    jstr(&env, if list.is_empty() { String::new() } else { format!("{at}\n{}", list.join("\n")) })
}

/// Set encoder i to its choice j, if that still reads `text`.
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_choose<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, i: jint, j: jint, text: JString<'l>) {
    let Ok(text) = env.get_string(&text).map(String::from) else { return };
    app().send(Cmd::Choose { enc: i as usize, option: j as usize, text });
}

/// What encoder i is called now ("" unknown).
#[no_mangle]
pub extern "system" fn Java_com_criapix_fm1droid_Native_encName(env: JNIEnv, _c: JClass, i: jint) -> jstring {
    let name = app().shared.view.lock().unwrap().labels.get(i as usize).map_or(String::new(), |l| l.name.clone());
    jstr(&env, name)
}

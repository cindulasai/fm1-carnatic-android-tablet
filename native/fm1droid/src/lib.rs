//! FM1 Carnatic for Android: the instrument (C, core/) on its engine thread, the sound out, the panel, JNI.

pub mod app;
pub mod carnatic;
pub mod engine;
pub mod flashrec;
pub mod layout;
#[allow(dead_code)]
mod panel;
pub mod resample;
pub mod tune;
pub mod ui;

#[cfg(target_os = "android")]
mod aaudio;
#[cfg(target_os = "android")]
mod jni_api;

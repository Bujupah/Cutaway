//! Window insets from the activity. Text is typed on the game's own keyboard (`ui::keyboard`).
use crate::ui::safe_area::SafeArea;
use bevy::prelude::*;
use jni::{JNIEnv, objects::JClass};
use std::sync::Mutex;

static INSETS: Mutex<[i32; 4]> = Mutex::new([0; 4]);

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_cutaway_game_CutawayActivity_setInsets(
    _: JNIEnv,
    _: JClass,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    *INSETS.lock().unwrap() = [left, top, right, bottom];
}

pub fn insets(scale: f32) -> SafeArea {
    let [left, top, right, bottom] = INSETS.lock().unwrap().map(|v| v as f32 / scale);
    SafeArea {
        left,
        top,
        right,
        bottom,
        ..default()
    }
}

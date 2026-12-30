//! NativeActivity forwards touches but Android IMEs need a real text editor.
//! Keep validation and submission in the game's existing EditableText systems.
use crate::ui::safe_area::SafeArea;
use bevy::{
    android::ANDROID_APP,
    input_focus::InputFocus,
    prelude::*,
    text::{EditableText, TextEdit},
};
use jni::{
    JNIEnv, JavaVM,
    objects::{JClass, JObject, JString, JValue},
};
use std::sync::Mutex;

static INSETS: Mutex<[i32; 4]> = Mutex::new([0; 4]);
static EDIT: Mutex<Option<(Entity, Option<String>)>> = Mutex::new(None);

pub fn plugin(app: &mut App) {
    app.add_observer(open_editor)
        .add_systems(PreUpdate, apply_edit);
}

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
    }
}

fn open_editor(
    click: On<PointerClick>,
    fields: Query<(Entity, &EditableText, Option<&Name>)>,
    children: Query<&Children>,
) {
    if click.entity != click.original_event_target() || click.button != PointerButton::Primary {
        return;
    }
    // The padded frame around the input can also receive the tap.
    let target = fields.get(click.entity).ok().or_else(|| {
        children
            .get(click.entity)
            .ok()?
            .iter()
            .find_map(|child| fields.get(child).ok())
    });
    let Some((id, field, name)) = target else {
        return;
    };
    let Some(app) = ANDROID_APP.get() else { return };
    let title = name.map_or("Puzzle answer", Name::as_str);
    let value = field.value().to_string();
    let max = field.max_characters.unwrap_or(256) as i32;
    // SAFETY: AndroidApp owns both JNI pointers and outlives this call. The
    // borrowed activity reference must never be freed by us.
    let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: jni::errors::Result<()> = env.with_local_frame(8, |env| {
        let title = env.new_string(title)?;
        let value = env.new_string(value)?;
        env.call_method(
            &activity,
            "edit",
            "(JLjava/lang/String;Ljava/lang/String;I)V",
            &[
                JValue::Long(id.to_bits() as i64),
                JValue::Object(&title),
                JValue::Object(&value),
                JValue::Int(max),
            ],
        )?;
        Ok(())
    });
    if let Err(err) = result {
        let _ = env.exception_clear();
        error!("Could not open Android keyboard: {err}");
    }
}

// Called on the Android UI thread. The entity generation guards against
// applying a delayed result to a replacement field on a different screen.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_cutaway_game_CutawayActivity_finishEdit(
    mut env: JNIEnv,
    _: JClass,
    id: i64,
    text: JString,
) {
    let Some(entity) = Entity::try_from_bits(id as u64) else {
        return;
    };
    let value = if text.is_null() {
        None
    } else {
        env.get_string(&text).ok().map(String::from)
    };
    *EDIT.lock().unwrap() = Some((entity, value));
}

fn apply_edit(mut fields: Query<&mut EditableText>, mut focus: ResMut<InputFocus>) {
    let Some((id, value)) = EDIT.lock().unwrap().take() else {
        return;
    };
    if let Ok(mut field) = fields.get_mut(id) {
        if let Some(value) = value {
            field.queue_edit(TextEdit::SelectAll);
            if value.is_empty() {
                field.queue_edit(TextEdit::Backspace);
            } else {
                field.queue_edit(TextEdit::Insert(value.into()));
            }
        }
        if focus.get() == Some(id) {
            focus.clear();
        }
    }
}

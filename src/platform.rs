//! Shared flags for phones and the browser build.
//! Touch copy, no Quit button, and the hourglass era swap follow the iOS layout.

/// True on iOS, Android, and in the web build, where a finger is the main pointer.
pub const TOUCH: bool = cfg!(any(target_os = "ios", target_os = "android", target_arch = "wasm32"));

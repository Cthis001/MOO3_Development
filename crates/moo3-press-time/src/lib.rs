//! The two things about the mouse that only Windows itself can be asked:
//! when a press was made, and to let the pointer go.
//!
//! winit hands events on without their times. On a computer slow to draw, a
//! press is seen only once the picture before it is done, and nothing the
//! game can measure tells a quick second press from a slow one. Windows
//! stamps each message as it is made (`GetMessageTime`), and that is the only
//! way to ask.
//!
//! Wine holds the pointer once a mouse button is pressed in a window as large
//! as the screen, and goes on when that window grows small again: every move
//! and press then goes to a window of Wine's own. `ClipCursor` ends that.
//!
//! The calls are `unsafe` only because they are foreign: they touch no memory
//! of ours. They stand in a crate of their own so that `unsafe` stays
//! forbidden in every other.

/// The time in milliseconds, from some start and wrapping round, of the
/// window message being handled. `None` where the system gives none.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn of_this_message() -> Option<u32> {
    // SAFETY: no arguments and no preconditions; it reads the calling
    // thread's last message time.
    let t = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetMessageTime() };
    Some(t as u32)
}

/// The time in milliseconds, from some start and wrapping round, of the
/// window message being handled. `None` where the system gives none.
#[cfg(not(windows))]
pub fn of_this_message() -> Option<u32> {
    None
}

/// Lets the pointer go anywhere on the screen, whatever held it. To be
/// called once a window has left full screen.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn free_pointer() {
    // SAFETY: no rectangle means no limits; nothing is read or kept. It fails
    // only where there is no pointer to hold.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor(std::ptr::null()) };
}

/// Lets the pointer go anywhere on the screen. Nothing holds it here.
#[cfg(not(windows))]
pub fn free_pointer() {}

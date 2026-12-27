//! When the system says a press of the mouse was made.
//!
//! winit hands events on without their times. On a computer slow to draw, a
//! press is seen only once the picture before it is done, and nothing the
//! game can measure tells a quick second press from a slow one. Windows
//! stamps each message as it is made (`GetMessageTime`), and that is the only
//! way to ask. The call is `unsafe` only because it is foreign: it takes
//! nothing, returns a number and touches no memory of ours. It stands in a
//! crate of its own so that `unsafe` stays forbidden in every other.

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

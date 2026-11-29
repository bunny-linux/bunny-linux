//! Giving the screen and keyboard back to the terminal.
//!
//! On the live USB the installer draws straight to the screen. While it runs,
//! Slint puts the console in graphics mode (so the text console doesn't draw
//! over it) and turns the console's keyboard off (so keys don't also pile up
//! in the shell underneath). Slint undoes both when its event loop ends
//! normally, but not when the process exits in the middle of it, and that
//! left "Use the terminal instead" at a terminal you couldn't type in.
//!
//! So the installer now ends its event loop instead of exiting, and as a
//! second line of defence a [`Guard`] notes the console's modes before Slint
//! starts and puts sane ones back when it's dropped (also after a panic).
//! `bunny-installer --reset-console` does the same from the shell, for the
//! live USB's login script to run after the installer whatever happened.

use std::os::fd::RawFd;

/// The console's display mode (`KDSETMODE`/`KDGETMODE`).
const KDGETMODE: libc::c_ulong = 0x4B3B;
const KDSETMODE: libc::c_ulong = 0x4B3A;
pub const KD_TEXT: i32 = 0x00;

/// The console's keyboard mode (`KDSKBMODE`/`KDGKBMODE`).
const KDGKBMODE: libc::c_ulong = 0x4B44;
const KDSKBMODE: libc::c_ulong = 0x4B45;
pub const K_XLATE: i32 = 0x01;
pub const K_UNICODE: i32 = 0x03;

/// The console's modes at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modes {
    pub display: i32,
    pub keyboard: i32,
}

/// What to set so the terminal shows text and takes typing again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fix {
    pub display: Option<i32>,
    pub keyboard: Option<i32>,
}

/// A keyboard mode a shell can type in.
fn can_type(keyboard: i32) -> bool {
    matches!(keyboard, K_XLATE | K_UNICODE)
}

/// Works out what to put back, given the modes before the installer started
/// (if known) and the modes now. The display goes back to text; the keyboard
/// goes back to what it was, or to Unicode if that wasn't a typing mode
/// either (an earlier run that was killed, say). Nothing is set that's
/// already right.
pub fn fix(before: Option<Modes>, now: Modes) -> Fix {
    let display = (now.display != KD_TEXT).then_some(KD_TEXT);
    let wanted = match before {
        Some(b) if can_type(b.keyboard) => b.keyboard,
        _ => K_UNICODE,
    };
    let keyboard = if now.keyboard == wanted || (before.is_none() && can_type(now.keyboard)) {
        None
    } else {
        Some(wanted)
    };
    Fix { display, keyboard }
}

/// The console's modes, or `None` when `fd` isn't a text console (a
/// terminal window, a pipe, or SSH).
pub fn read(fd: RawFd) -> Option<Modes> {
    let mut display: libc::c_int = 0;
    let mut keyboard: libc::c_int = 0;
    // SAFETY: both ioctls write one int to the pointer given; on anything
    // that isn't a console they fail with ENOTTY/EINVAL and write nothing.
    unsafe {
        if libc::ioctl(fd, KDGETMODE as _, &mut display) != 0 {
            return None;
        }
        if libc::ioctl(fd, KDGKBMODE as _, &mut keyboard) != 0 {
            return None;
        }
    }
    Some(Modes { display, keyboard })
}

/// Applies a [`Fix`]. Returns whether everything it tried worked.
pub fn apply(fd: RawFd, fix: Fix) -> bool {
    let mut ok = true;
    // SAFETY: both ioctls take a plain int argument.
    unsafe {
        if let Some(mode) = fix.display {
            ok &= libc::ioctl(fd, KDSETMODE as _, mode as libc::c_ulong) == 0;
        }
        if let Some(mode) = fix.keyboard {
            // Throw away keys typed while the keyboard was off, so they
            // don't run in the shell.
            libc::tcflush(fd, libc::TCIFLUSH);
            ok &= libc::ioctl(fd, KDSKBMODE as _, mode as libc::c_ulong) == 0;
        }
    }
    ok
}

/// Puts the console on `fd` back into text mode with a working keyboard.
/// Does nothing (and returns true) when `fd` isn't a console.
pub fn reset(fd: RawFd) -> bool {
    match read(fd) {
        Some(now) => apply(fd, fix(None, now)),
        None => true,
    }
}

/// Notes the console's modes now and makes sure the terminal works again
/// when dropped.
pub struct Guard {
    fd: RawFd,
    before: Option<Modes>,
}

impl Guard {
    /// For the console on standard input (the installer's own on the USB).
    pub fn stdin() -> Self {
        let fd = libc::STDIN_FILENO;
        Self {
            fd,
            before: read(fd),
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if self.before.is_none() {
            return;
        }
        if let Some(now) = read(self.fd) {
            apply(self.fd, fix(self.before, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The modes Slint and a killed run can leave behind.
    const KD_GRAPHICS: i32 = 0x01;
    const K_RAW: i32 = 0x00;
    const K_MEDIUMRAW: i32 = 0x02;
    const K_OFF: i32 = 0x04;

    fn m(display: i32, keyboard: i32) -> Modes {
        Modes { display, keyboard }
    }

    #[test]
    fn nothing_to_do_when_slint_already_gave_it_back() {
        let before = m(KD_TEXT, K_UNICODE);
        assert_eq!(fix(Some(before), before), Fix::default());
    }

    #[test]
    fn graphics_and_keyboard_off_go_back_to_what_they_were() {
        let before = m(KD_TEXT, K_UNICODE);
        let fixed = fix(Some(before), m(KD_GRAPHICS, K_OFF));
        assert_eq!(fixed.display, Some(KD_TEXT));
        assert_eq!(fixed.keyboard, Some(K_UNICODE));
    }

    #[test]
    fn an_xlate_console_stays_xlate() {
        let fixed = fix(Some(m(KD_TEXT, K_XLATE)), m(KD_TEXT, K_OFF));
        assert_eq!(fixed.keyboard, Some(K_XLATE));
        assert_eq!(fixed.display, None);
    }

    #[test]
    fn a_console_left_broken_before_we_started_gets_unicode() {
        // An earlier run that was killed left the keyboard off.
        let fixed = fix(Some(m(KD_GRAPHICS, K_OFF)), m(KD_GRAPHICS, K_OFF));
        assert_eq!(fixed.display, Some(KD_TEXT));
        assert_eq!(fixed.keyboard, Some(K_UNICODE));
        for raw in [K_RAW, K_MEDIUMRAW] {
            assert_eq!(
                fix(Some(m(KD_TEXT, raw)), m(KD_TEXT, raw)).keyboard,
                Some(K_UNICODE)
            );
        }
    }

    #[test]
    fn reset_without_knowing_before_leaves_a_working_keyboard_alone() {
        assert_eq!(fix(None, m(KD_TEXT, K_XLATE)), Fix::default());
        assert_eq!(fix(None, m(KD_TEXT, K_UNICODE)), Fix::default());
        let fixed = fix(None, m(KD_GRAPHICS, K_OFF));
        assert_eq!(
            fixed,
            Fix {
                display: Some(KD_TEXT),
                keyboard: Some(K_UNICODE)
            }
        );
    }

    #[test]
    fn not_a_console_is_left_alone() {
        // A pipe isn't a console: nothing is read, and resetting is a no-op.
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        assert_eq!(read(fds[0]), None);
        assert!(reset(fds[0]));
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }
}

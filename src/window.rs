use anyhow::{Result, ensure};
use std::ffi::{CStr, c_char};

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum Half {
    Refresh,
    Left,
    Right,
    Top,
    Bottom,
}

pub const SHORTCUTS: [(&str, Half); 4] = [
    ("cmd+left", Half::Left),
    ("cmd+right", Half::Right),
    ("cmd+up", Half::Top),
    ("cmd+down", Half::Bottom),
];

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Mode {
    Keyboard,
    #[default]
    Snap,
    Auto,
}

impl Mode {
    pub fn current() -> Self {
        match unsafe { saved_mode() } {
            0 => Self::Keyboard,
            2 => Self::Auto,
            _ => Self::Snap,
        }
    }
    pub fn save(self) {
        unsafe { store_mode(self as i32) }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Keyboard => "Halves — Keyboard · text navigation",
            Self::Snap => "Halves — Snap · ⌘ + arrows snap windows",
            Self::Auto => "Halves — Auto · tile windows around your selection",
        }
    }
}

unsafe extern "C" {
    fn halves_new() -> u64;
    fn halves_free(desktop: u64);
    fn arrange_windows(desktop: u64, side: Half, manual: bool) -> *const c_char;
    fn blood_last_trap_code() -> i32;
    fn saved_mode() -> i32;
    fn store_mode(mode: i32);
    pub fn watch_windows(enabled: bool, refresh: extern "C" fn(bool));
}

#[derive(Default)]
pub struct Desktop(u64);

impl Drop for Desktop {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { halves_free(self.0) };
            assert_eq!(
                unsafe { blood_last_trap_code() },
                0,
                "Blood failed to release the desktop"
            );
        }
    }
}

impl Desktop {
    pub fn update(&mut self, mode: Mode, side: Half, manual: bool) -> Result<()> {
        if mode == Mode::Keyboard || (mode == Mode::Snap && matches!(side, Half::Refresh)) {
            return Ok(());
        }
        if mode == Mode::Auto && self.0 == 0 {
            self.0 = unsafe { halves_new() };
            let trap = unsafe { blood_last_trap_code() };
            ensure!(trap == 0, "Blood could not create a desktop ({trap})");
        }
        let message = unsafe { arrange_windows(self.0, side, manual) };
        let trap = unsafe { blood_last_trap_code() };
        ensure!(trap == 0, "Blood tiling failed ({trap})");
        let message = unsafe { CStr::from_ptr(message) }.to_str()?;
        ensure!(message.is_empty(), "{message}");
        Ok(())
    }
}

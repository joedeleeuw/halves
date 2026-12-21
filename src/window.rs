use anyhow::{Result, ensure};
use serde::Deserialize;
use std::ffi::{CStr, c_char, c_void};
use std::process::Command;

#[derive(Clone, Copy)]
pub enum Half {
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

#[derive(Default, Clone, Copy)]
#[repr(C)]
struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

unsafe extern "C" {
    fn capture_window(pid: &mut i32, area: &mut Frame, window: &mut *mut c_void) -> bool;
    fn matches_window(window: *mut c_void, pid: i32, number: u32) -> bool;
    fn place_window(window: *mut c_void, pid: i32, frame: Frame, right: bool, bottom: bool)
    -> bool;
    fn spaceman_path() -> *const c_char;
    fn CFRelease(object: *mut c_void);
}

struct Focus(*mut c_void);

impl Drop for Focus {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

impl Half {
    pub fn snap(self) -> Result<()> {
        let mut pid = 0;
        let mut area = Frame::default();
        let mut window = std::ptr::null_mut();
        ensure!(
            unsafe { capture_window(&mut pid, &mut area, &mut window) },
            "Select a resizable window"
        );
        let focus = Focus(window);
        focus.detach(pid)?;
        let right = matches!(self, Half::Right);
        let bottom = matches!(self, Half::Bottom);
        let (origin, length, second) = match self {
            Half::Left | Half::Right => (&mut area.x, &mut area.width, right),
            Half::Top | Half::Bottom => (&mut area.y, &mut area.height, bottom),
        };
        let first = (*length / 2.).floor();
        if second {
            *origin += first;
            *length -= first;
        } else {
            *length = first;
        }
        ensure!(
            unsafe { place_window(focus.0, pid, area, right, bottom) },
            "Could not position the focused window"
        );
        Ok(())
    }
}

#[derive(Deserialize)]
struct Status {
    mode: String,
}

#[derive(Deserialize)]
struct Layout {
    focused: Option<Window>,
    tiles: Vec<Entry>,
    floating: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    window: Window,
}

#[derive(Deserialize, PartialEq)]
struct Window {
    app: App,
    window_id: u32,
}

#[derive(Deserialize, PartialEq)]
struct App {
    pid: i32,
}

impl Focus {
    fn detach(&self, pid: i32) -> Result<()> {
        let path = unsafe { spaceman_path() };
        if path.is_null() {
            return Ok(());
        }
        let cli = unsafe { CStr::from_ptr(path) }.to_str()?.to_owned();
        let control = |command| -> Result<Vec<u8>> {
            let output = Command::new(&cli).args(["ctl", command]).output()?;
            ensure!(
                output.status.success(),
                "Spaceman {command} failed. {}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(output.stdout)
        };
        let layout = || -> Result<Layout> { Ok(serde_json::from_slice(&control("debug")?)?) };
        let before = layout()?;
        let Some(focused) = before.focused else {
            return Ok(());
        };
        if focused.app.pid != pid || !before.tiles.iter().any(|tile| tile.window == focused) {
            return Ok(());
        }
        let status: Status = serde_json::from_slice(&control("status")?)?;
        if status.mode != "automatic" {
            return Ok(());
        }
        ensure!(
            unsafe { matches_window(self.0, pid, focused.window_id) },
            "Spaceman focus changed"
        );
        control("float")?;
        ensure!(
            layout()?
                .floating
                .iter()
                .any(|entry| entry.window == focused),
            "Spaceman did not release the tile"
        );
        Ok(())
    }
}

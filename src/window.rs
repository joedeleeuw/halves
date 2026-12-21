use crate::layout::{Frame, Half, Id, Layout, Minimum};
use anyhow::{Result, bail, ensure};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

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

#[repr(C)]
struct Window {
    element: *mut c_void,
    id: Id,
    display: u32,
    area: Frame,
    frame: Frame,
    focused: bool,
}

impl Drop for Window {
    fn drop(&mut self) {
        if !self.element.is_null() {
            unsafe { CFRelease(self.element) }
        }
    }
}

#[derive(Default)]
struct Snapshot {
    windows: Vec<Window>,
    alive: HashSet<Id>,
}

unsafe extern "C" {
    fn collect_windows(
        snapshot: *mut c_void,
        focus_only: bool,
        visit: extern "C" fn(*mut c_void, Window),
    );
    fn place_window(element: *mut c_void, target: Frame, actual: &mut Frame) -> bool;
    fn remains_focused(element: *mut c_void) -> bool;
    fn CFRelease(object: *mut c_void);
    fn saved_mode() -> i32;
    fn store_mode(mode: i32);
    pub fn watch_windows(enabled: bool, refresh: extern "C" fn(bool));
}

extern "C" fn visit(snapshot: *mut c_void, window: Window) {
    let snapshot = unsafe { &mut *snapshot.cast::<Snapshot>() };
    snapshot.alive.insert(window.id);
    if !window.element.is_null() {
        snapshot.windows.push(window)
    }
}

impl Window {
    fn place(&mut self, target: Frame) -> Result<()> {
        if !self.frame.near(target) {
            ensure!(
                unsafe { place_window(self.element, target, &mut self.frame) },
                "A window refused placement"
            );
        }
        Ok(())
    }
    fn guard_focus(&self) -> Result<()> {
        ensure!(
            unsafe { remains_focused(self.element) },
            "Window focus changed"
        );
        Ok(())
    }
    fn snap(&mut self, side: Half) -> Result<()> {
        self.guard_focus()?;
        let mut min = Minimum::default();
        let target = self.area.half(side, min).unwrap();
        self.place(target)?;
        if min.learn(target, self.frame) {
            self.guard_focus()?;
            self.place(
                self.area
                    .half(side, min)
                    .ok_or_else(|| anyhow::anyhow!("Window is larger than the display"))?,
            )?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Screen {
    layout: Layout,
    last: HashMap<Id, Frame>,
    area: Frame,
    members: HashSet<Id>,
}

#[derive(Default)]
pub struct Desktop {
    screens: HashMap<u32, Vec<Screen>>,
}

impl Desktop {
    pub fn update(&mut self, mode: Mode, side: Option<Half>, manual: bool) -> Result<()> {
        if mode == Mode::Keyboard || (mode == Mode::Snap && side.is_none()) {
            return Ok(());
        }
        let mut snapshot = Snapshot::default();
        unsafe { collect_windows((&raw mut snapshot).cast(), mode == Mode::Snap, visit) };
        let mut request = None;
        if let Some(half) = side {
            let Some(win) = snapshot.windows.iter_mut().find(|w| w.focused) else {
                bail!("Select a resizable window")
            };
            if mode == Mode::Snap {
                return win.snap(half);
            }
            win.guard_focus()?;
            request = Some((win.id, half));
        }
        let mut by_display: HashMap<u32, Vec<Window>> = HashMap::new();
        let mut location = HashMap::new();
        for win in snapshot.windows {
            location.insert(win.id, win.display);
            by_display.entry(win.display).or_default().push(win);
        }
        for (display, spaces) in &mut self.screens {
            spaces.retain_mut(|screen| {
                screen.members.retain(|id| {
                    let retain = snapshot.alive.contains(id)
                        && location.get(id).is_none_or(|d| d == display);
                    if !retain {
                        screen.layout.forget(*id);
                    }
                    retain
                });
                !screen.members.is_empty()
            });
        }
        let mut result = Ok(());
        for (display, mut windows) in by_display {
            if request.is_some_and(|(id, _)| location[&id] != display) {
                continue;
            }
            let spaces = self.screens.entry(display).or_default();
            let current = spaces
                .iter()
                .position(|s| windows.iter().any(|w| s.members.contains(&w.id)))
                .unwrap_or_else(|| {
                    spaces.push(Screen::default());
                    spaces.len() - 1
                });
            if let Err(error) = spaces[current].arrange(&mut windows, request, manual) {
                result = Err(error)
            }
        }
        result
    }
}

impl Screen {
    fn arrange(
        &mut self,
        windows: &mut [Window],
        request: Option<(Id, Half)>,
        manual: bool,
    ) -> Result<()> {
        let area = windows[0].area;
        let changed = self.area != area
            || self.last.len() != windows.len()
            || windows.iter().any(|w| !self.last.contains_key(&w.id));
        if !changed
            && request.is_none()
            && (!manual || windows.iter().all(|w| self.last[&w.id].near(w.frame)))
        {
            return Ok(());
        }
        self.area = area;
        self.layout
            .minimums
            .retain(|id, _| windows.iter().any(|w| w.id == *id));
        for win in windows.iter() {
            self.members.insert(win.id);
            self.layout.add(win.id, area);
            if manual && !changed && request.is_none() {
                self.layout
                    .edit(win.id, area, self.last[&win.id], win.frame);
            }
        }
        if let Some((id, half)) = request {
            self.layout.snap(id, half)
        }
        let outcome = self.apply(windows, request.map(|(id, _)| id));
        self.last = windows.iter().map(|w| (w.id, w.frame)).collect();
        outcome
    }

    fn apply(&mut self, windows: &mut [Window], focused: Option<Id>) -> Result<()> {
        for _ in 0..2 {
            let Some(mut frames) = self.layout.plan(self.area) else {
                bail!("These windows need more space")
            };
            frames.sort_by_key(|(id, _)| Some(*id) != focused);
            let mut constrained = false;
            for (id, target) in frames {
                if let Some(focus) = focused {
                    windows
                        .iter()
                        .find(|w| w.id == focus)
                        .unwrap()
                        .guard_focus()?;
                }
                let win = windows.iter_mut().find(|w| w.id == id).unwrap();
                win.place(target)?;
                constrained |= self
                    .layout
                    .minimums
                    .get_mut(&id)
                    .unwrap()
                    .learn(target, win.frame);
            }
            if !constrained {
                return Ok(());
            }
        }
        bail!("A window could not fit the layout")
    }
}

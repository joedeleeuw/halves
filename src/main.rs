mod panel;
mod window;

use anyhow::Result;
use rune::privacy::{self, Permission};
use rune::{
    App, AppHandle, AppSpec, OverlayHandle, ShortcutId, Tray, TrayEvent, TrayIcon, TrayItem,
    TraySpec, el, login_item,
};
use std::sync::OnceLock;
use std::time::Duration;

const ACCESS: Permission = Permission::Accessibility;
const ACTIVE: &str = "Halves — ⌘ + arrows snap windows";

unsafe extern "C" {
    fn observe_activation(refresh: extern "C" fn());
    fn is_paused() -> bool;
    fn set_paused(paused: bool);
}

struct Handles {
    app: AppHandle<Halves>,
    panel: OverlayHandle<bool>,
}

static HANDLES: OnceLock<Handles> = OnceLock::new();

fn handles() -> &'static Handles {
    HANDLES.get().expect("Rune has not initialized Halves")
}

struct Halves {
    tray: Tray,
    keys: Vec<ShortcutId>,
    showing: bool,
    granted: bool,
}

fn icon(active: bool) -> TrayIcon {
    let mut pixels = vec![0u8; 36 * 28 * 4];
    for y in 0i32..28 {
        for x in 0i32..36 {
            let dx = (x - x.clamp(6, 29)) as f32;
            let dy = (y - y.clamp(6, 21)) as f32;
            let distance = dx.hypot(dy);
            let inside = (distance - 3.).clamp(0., 1.);
            let outside = (7. - distance).clamp(0., 1.);
            let bar = if active {
                x <= 17
            } else {
                (17..=18).contains(&x)
            };
            pixels[((y * 36 + x) * 4 + 3) as usize] =
                (255. * outside * if bar { 1. } else { inside }) as u8;
        }
    }
    TrayIcon::rgba(36, 28, pixels)
        .point_size(18., 14.)
        .template(true)
}

impl Halves {
    fn new() -> Self {
        let spec = TraySpec::new("com.joedeleeuw.halves", "Halves", icon(false));
        let tray = Tray::new(spec, |event| {
            handles().app.update(move |app, _| app.event(event));
        })
        .expect("Could not create the Halves menu bar item");
        Self {
            tray,
            keys: Vec::new(),
            showing: false,
            granted: false,
        }
    }

    fn menu(&self) {
        let mut commands = vec![];
        if !self.granted {
            commands.push(TrayItem::action("access", "Allow Accessibility Access…"));
        }
        commands.push(TrayItem::check(
            "login",
            "Open at Login",
            login_item::status().is_enabled(),
        ));
        commands.push(TrayItem::Separator);
        commands.push(TrayItem::action("quit", "Quit Halves"));
        self.tray.set_menu(commands);
    }

    fn enable(&mut self) -> Result<()> {
        for (chord, half) in window::SHORTCUTS {
            let id = handles()
                .app
                .register_shortcut(chord.parse()?, move |app, _| {
                    app.hide();
                    match half.snap() {
                        Ok(()) => app.tray.set_tooltip(ACTIVE),
                        Err(error) => app.report(error),
                    }
                })?;
            self.keys.push(id);
        }
        Ok(())
    }

    fn disable(&mut self) {
        for id in self.keys.drain(..) {
            handles()
                .app
                .unregister_shortcut(id)
                .expect("Could not release a Halves shortcut");
        }
    }

    fn sync(&mut self) {
        self.granted = privacy::status(ACCESS).is_granted();
        let enabled = self.granted && !unsafe { is_paused() };
        let mut title = if !self.granted {
            "Halves needs Accessibility access"
        } else if enabled {
            ACTIVE
        } else {
            "Halves — shortcuts paused"
        };
        if !enabled {
            self.disable();
        } else if self.keys.is_empty()
            && let Err(error) = self.enable()
        {
            self.disable();
            title = "Halves could not register ⌘ + arrows";
            eprintln!("{error}");
        }
        let active = !self.keys.is_empty();
        self.tray
            .set_icon(icon(active))
            .expect("Could not update the Halves icon");
        self.tray.set_tooltip(title);
        self.tray.set_accessibility_label(title);
        self.menu();
        handles()
            .panel
            .update(move |selected, _| *selected = active);
        eprintln!("{title}");
    }

    fn choose(&mut self, enabled: bool) {
        unsafe { set_paused(!enabled) };
        self.sync();
        self.hide();
        if enabled && !self.granted {
            self.open_access();
        }
    }

    fn hide(&mut self) {
        if self.showing {
            self.showing = false;
            handles().panel.fade_out(Duration::from_millis(120));
            self.tray.set_highlighted(false);
        }
    }

    fn report(&self, error: impl std::fmt::Display) {
        eprintln!("{error}");
        self.tray.set_tooltip(format!("Halves — {error}"));
    }

    fn event(&mut self, event: TrayEvent) {
        match event {
            TrayEvent::Activate { .. } if self.showing => self.hide(),
            TrayEvent::Activate { .. } => {
                let Some(placement) = self.tray.rect().and_then(panel::position) else {
                    self.report("Could not locate the menu bar");
                    return;
                };
                let panel = &handles().panel;
                panel.set_placement(Some(placement));
                panel.fade_in(Duration::from_millis(150));
                panel.request_keys();
                self.showing = true;
                self.tray.set_highlighted(true);
            }
            TrayEvent::MenuOpened => self.hide(),
            TrayEvent::Menu(id) => match id.as_str() {
                "access" => self.open_access(),
                "login" => {
                    match login_item::set_enabled(!login_item::status().is_enabled()) {
                        Ok(login_item::LoginItemStatus::RequiresApproval) => {
                            if let Err(error) = login_item::open_settings() {
                                self.report(error)
                            }
                        }
                        Err(error) => self.report(error),
                        _ => {}
                    }
                    self.menu();
                }
                "quit" => handles().app.quit(),
                _ => {}
            },
            _ => {}
        }
    }

    fn open_access(&self) {
        if !self.granted
            && let Err(error) = privacy::open_privacy_settings(ACCESS)
        {
            self.report(error);
        }
    }
}

extern "C" fn check_access() {
    handles().app.update(|app, _| {
        if app.granted != privacy::status(ACCESS).is_granted() {
            app.sync()
        }
    });
}

fn main() {
    let mut app = App::new(AppSpec::new("Halves", panel::SIZE, Halves::new, |_, _| {
        el()
    }))
    .accessory()
    .windowless()
    .keep_running();
    let panel = app.overlay(panel::spec(), false);
    HANDLES
        .set(Handles {
            app: app.handle(),
            panel,
        })
        .ok()
        .unwrap();
    handles().app.update(|app, _| {
        unsafe { observe_activation(check_access) };
        app.sync();
        if !app.granted {
            privacy::request(ACCESS, |_| check_access());
        }
    });
    app.run();
}

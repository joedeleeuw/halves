use crate::{check_access, handles};
use anyhow::{Context, Result};
use rune::{
    Cursor, Cx, DragImage, DragItem, El, Key, KeyPolicy, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, Pixels, SystemMaterial, TextStyle, col, el, row, text, tok,
};
use std::path::PathBuf;

const WIDTH: f32 = 276.;
const HEIGHT: f32 = 220.;
const PAD: f32 = 12.;
const SIZE: (f32, f32) = (WIDTH + 2. * PAD, HEIGHT + 2. * PAD);

unsafe extern "C" {
    pub fn guide_seen() -> bool;
    fn mark_guide_seen();
    fn watch_settings(enabled: bool, refresh: extern "C" fn());
    fn settings_position(width: f32, height: f32, x: &mut f32, y: &mut f32) -> i32;
}

#[derive(Default)]
pub enum Session {
    #[default]
    Closed,
    Opening,
    Visible(OverlayPlacement),
}

impl Session {
    pub fn start(&mut self) -> Result<()> {
        let guide = Guide::load()?;
        rune::privacy::open_privacy_settings(crate::ACCESS)?;
        handles().guide.update(move |state, _| *state = Some(guide));
        *self = Self::Opening;
        self.follow();
        Ok(())
    }

    pub fn close(&mut self) {
        if matches!(self, Self::Closed) {
            return;
        }
        *self = Self::Closed;
        unsafe { watch_settings(false, check_access) };
        handles().guide.hide();
        handles().guide.update(|state, _| *state = None);
    }

    pub fn follow(&mut self) {
        if matches!(self, Self::Closed) {
            return;
        }
        let (mut x, mut y) = (0., 0.);
        let side = unsafe { settings_position(WIDTH, HEIGHT, &mut x, &mut y) };
        if side == 0 && matches!(self, Self::Visible(_)) {
            self.close();
            return;
        }
        unsafe { watch_settings(true, check_access) };
        if side == 0 {
            return;
        }
        let placement = OverlayPlacement::Rect {
            x: x - PAD,
            y: y - PAD,
            width: SIZE.0,
            height: SIZE.1,
        };
        if matches!(self, Self::Visible(last) if *last == placement) {
            return;
        }
        let panel = &handles().guide;
        panel.update(move |state, _| {
            if let Some(guide) = state {
                guide.points_left = side > 0;
            }
        });
        panel.set_placement(Some(placement));
        if matches!(self, Self::Opening) {
            panel.show();
            unsafe { mark_guide_seen() };
        }
        *self = Self::Visible(placement);
    }
}

pub struct Guide {
    bundle: PathBuf,
    icon: Pixels,
    points_left: bool,
    dragging: bool,
}

impl Guide {
    fn load() -> Result<Self> {
        let exe = std::env::current_exe()?;
        let bundle = exe
            .ancestors()
            .find(|p| p.extension().is_some_and(|suffix| suffix == "app"))
            .context("Open Halves.app to set up window control")?
            .to_owned();
        let (width, height, pixels) = rune::image::app_icon_rgba(&bundle, 128)?;
        Ok(Self {
            bundle,
            icon: Pixels::from_rgba(width, height, pixels),
            points_left: true,
            dragging: false,
        })
    }
}

fn dismiss() {
    handles().app.update(|app, _| app.guide.close());
}

pub fn spec() -> OverlaySpec<Option<Guide>> {
    OverlaySpec::new("Set up Halves", SIZE, view)
        .options(OverlayOptions {
            input: OverlayInput::All,
            keys: KeyPolicy::OnDemand,
            ..Default::default()
        })
        .srgb_blend(true)
        .on_key(|_, key, _| {
            if key.key != Key::Escape {
                return false;
            }
            dismiss();
            true
        })
}

fn view(state: &Option<Guide>, cx: &mut Cx<Option<Guide>>) -> El {
    let Some(guide) = state else { return el() };
    let t = tok::theme(cx.system_dark());
    let accent = cx.accent();
    let arrow = text(if guide.points_left { "←" } else { "→" })
        .font(TextStyle::new(27., 600.))
        .color(accent);
    let label = col()
        .gap(2.)
        .child(text("Halves").font(TextStyle::new(15., 600.)).color(t.text))
        .child(
            text("Drag into the list")
                .font(tok::type_::LABEL)
                .color(t.text_secondary),
        );
    let icon = el().size(48., 48.).pixels(&guide.icon);
    let tile = row()
        .key("bundle")
        .size(WIDTH - 36., 68.)
        .center()
        .gap(12.)
        .radius(15.)
        .fill(t.card)
        .border(1., accent.alpha(0.42))
        .hover(accent.alpha(0.1))
        .press(accent.alpha(0.18))
        .cursor(Cursor::Grab)
        .role("button")
        .label("Show Halves in Finder")
        .help("Drag Halves to System Settings or click to show it in Finder")
        .focusable(true)
        .opacity(if guide.dragging { 0.5 } else { 1. })
        .children(if guide.points_left {
            [arrow, icon, label]
        } else {
            [icon, label, arrow]
        })
        .drag_out(|state: &Option<Guide>| {
            let guide = state.as_ref()?;
            let (width, height) = guide.icon.size();
            let image = DragImage::rgba(width, height, &guide.icon.rgba())?;
            Some(
                DragItem::new()
                    .file(&guide.bundle)
                    .image(image.size(48., 48.).hotspot(24., 24.)),
            )
        })
        .on_drag_start(|state: &mut Option<Guide>, _| {
            if let Some(guide) = state {
                guide.dragging = true;
            }
        })
        .on_drag_end(|state: &mut Option<Guide>, _, _| {
            if let Some(guide) = state {
                guide.dragging = false;
            }
        })
        .on_press(|state: &mut Option<Guide>| {
            if let Some(guide) = state
                && let Err(error) = rune::reveal_path(&guide.bundle)
            {
                handles().app.update(move |app, _| app.report(error));
            }
        });
    let close = el()
        .absolute(12., 12.)
        .size(24., 24.)
        .radius(12.)
        .key("close")
        .center()
        .fill(t.control_track)
        .hover(t.press)
        .role("button")
        .label("Close setup")
        .focusable(true)
        .child(text("×").font(TextStyle::new(17., 500.)).color(t.text))
        .on_press(|_: &mut Option<Guide>| dismiss());
    let lines = |first, second| {
        col()
            .items_center()
            .gap(1.)
            .child(text(first).font(tok::type_::BODY).color(t.text))
            .child(text(second).font(tok::type_::BODY).color(t.text))
    };
    let card = col()
        .size(WIDTH, HEIGHT)
        .center()
        .gap(12.)
        .radius(22.)
        .system_material(SystemMaterial::Glass)
        .shadow(2., 6., t.shadow)
        .child(
            el().absolute(0., 0.)
                .size(WIDTH, HEIGHT)
                .radius(22.)
                .fill(t.bg.alpha(if cx.system_reduced_transparency() {
                    1.
                } else {
                    0.82
                })),
        )
        .child(close)
        .child(
            text("Set up Halves")
                .font(TextStyle::new(16., 650.))
                .color(t.text),
        )
        .child(lines(
            "Halves needs permission to move",
            "and resize your windows.",
        ))
        .child(tile)
        .child(lines("Already listed? Choose Halves", "and allow access."));
    el().w_full().h_full().center().child(card)
}

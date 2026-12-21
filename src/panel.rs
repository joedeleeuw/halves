use crate::window::Mode;
use crate::{Halves, handles};
use rune::{
    Color, Cx, El, Key, KeyPolicy, OverlayInput, OverlayOptions, OverlayPlacement, OverlaySpec,
    SystemMaterial, col, el, row,
};

pub const SIZE: (f32, f32) = (158., 52.);
const INK: Color = Color {
    r: 0.02,
    g: 0.02,
    b: 0.02,
    a: 1.,
};

pub fn spec() -> OverlaySpec<Mode> {
    OverlaySpec::new("Halves", SIZE, view)
        .options(OverlayOptions {
            input: OverlayInput::All,
            keys: KeyPolicy::OnDemand,
            ..Default::default()
        })
        .srgb_blend(true)
        .on_focus(|_, focused, _| {
            if !focused {
                handles().app.update(|app, _| app.hide());
            }
        })
        .on_key(|_, key, _| {
            if key.key != Key::Escape {
                return false;
            }
            handles().app.update(|app, _| app.hide());
            true
        })
}

pub fn position([x, y, width, height]: [i32; 4]) -> Option<OverlayPlacement> {
    let display = rune::displays().into_iter().find(|display| {
        let (left, top) = display.position;
        let (w, h) = display.size;
        (left..left + w as i32).contains(&(x + width / 2))
            && (top..top + h as i32).contains(&(y + height / 2))
    })?;
    let scale = display.scale as f32;
    let [left, _, screen_width, _] = display.native_bounds().map(|n| n as f32);
    let center = (x as f32 + width as f32 / 2.) / scale;
    Some(OverlayPlacement::Rect {
        x: (center - SIZE.0 / 2.)
            .clamp(left, left + screen_width - SIZE.0)
            .round(),
        y: (y + height) as f32 / scale - 6.,
        width: SIZE.0,
        height: SIZE.1,
    })
}

fn keyboard(ink: Color) -> El {
    let keys = || {
        row()
            .gap(1.)
            .children((0..5).map(|_| el().size(2., 1.5).radius(0.4).fill(ink)))
    };
    col()
        .size(19., 13.)
        .center()
        .gap(1.25)
        .radius(3.)
        .border(1.4, ink)
        .child(keys())
        .child(keys())
        .child(el().size(8., 1.5).radius(0.5).fill(ink))
}

fn split(ink: Color) -> El {
    el().size(18., 14.)
        .radius(3.)
        .border(1.5, ink)
        .child(el().absolute(0., 0.).size(9., 14.).radius(2.).fill(ink))
}

fn tiles(ink: Color) -> El {
    row()
        .size(19., 14.)
        .gap(2.)
        .child(el().size(8., 14.).radius(2.).fill(ink))
        .child(
            col()
                .gap(2.)
                .child(el().size(9., 6.).radius(1.5).fill(ink))
                .child(el().size(9., 6.).radius(1.5).fill(ink)),
        )
}

fn choice(active: Mode, enabled: Mode, label: &'static str, icon: fn(Color) -> El) -> El {
    let selected = active == enabled;
    el().key(label)
        .size(44., 30.)
        .center()
        .role("button")
        .focusable(true)
        .no_focus_ring()
        .label(label)
        .help(label)
        .checked(selected)
        .child(icon(INK.alpha(if selected { 0.86 } else { 0.32 })))
        .on_press(move |_: &mut Mode| {
            handles()
                .app
                .update(move |app: &mut Halves, _| app.choose(enabled));
        })
}

fn view(active: &Mode, _: &mut Cx<Mode>) -> El {
    let pill = el()
        .key("selection")
        .absolute(3. + 46. * (*active as i32 as f32), 3.)
        .size(44., 30.)
        .radius(15.)
        .fill(Color::WHITE)
        .shadow(1., 1.5, INK.alpha(0.10))
        .motion(rune::tok::motion::SNAPPY);
    let capsule = row()
        .size(142., 36.)
        .padding(3.)
        .gap(2.)
        .radius(18.)
        .system_material(SystemMaterial::Glass)
        .child(
            el().absolute(0., 0.)
                .size(142., 36.)
                .radius(18.)
                .fill(Color {
                    r: 0.86,
                    g: 0.86,
                    b: 0.86,
                    a: 0.80,
                }),
        )
        .child(pill)
        .child(choice(
            *active,
            Mode::Keyboard,
            "Keyboard · Use ⌘ + arrows for text navigation",
            keyboard,
        ))
        .child(choice(
            *active,
            Mode::Snap,
            "Snap · Move only the focused window",
            split,
        ))
        .child(choice(
            *active,
            Mode::Auto,
            "Auto · Tile windows around the selected half",
            tiles,
        ));
    el().w_full().h_full().center().child(capsule)
}

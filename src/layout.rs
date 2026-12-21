use std::collections::{HashMap, HashSet};

pub type Id = u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Half {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Minimum {
    pub width: f64,
    pub height: f64,
}

impl Minimum {
    pub fn learn(&mut self, target: Frame, actual: Frame) -> bool {
        let wider = actual.width > target.width + 1. && actual.width > self.width;
        let taller = actual.height > target.height + 1. && actual.height > self.height;
        if wider {
            self.width = actual.width;
        }
        if taller {
            self.height = actual.height;
        }
        wider || taller
    }
}

#[derive(Clone, Copy, Debug)]
enum Axis {
    Across,
    Down,
}

impl Frame {
    fn split(
        self,
        axis: Axis,
        ratio: f64,
        first: Minimum,
        second: Minimum,
    ) -> Option<(Self, Self)> {
        let (length, lo, hi) = match axis {
            Axis::Across => (self.width, first.width, self.width - second.width),
            Axis::Down => (self.height, first.height, self.height - second.height),
        };
        if lo > hi {
            return None;
        }
        let offset = (length * ratio).floor().clamp(lo, hi);
        Some(match axis {
            Axis::Across => (
                Self {
                    width: offset,
                    ..self
                },
                Self {
                    x: self.x + offset,
                    width: length - offset,
                    ..self
                },
            ),
            Axis::Down => (
                Self {
                    height: offset,
                    ..self
                },
                Self {
                    y: self.y + offset,
                    height: length - offset,
                    ..self
                },
            ),
        })
    }

    pub fn half(self, side: Half, minimum: Minimum) -> Option<Self> {
        let empty = Minimum::default();
        let (a, b) = if side.first() {
            (minimum, empty)
        } else {
            (empty, minimum)
        };
        self.split(side.axis(), 0.5, a, b)
            .map(|(a, b)| if side.first() { a } else { b })
    }

    pub fn near(self, other: Self) -> bool {
        [
            self.x - other.x,
            self.y - other.y,
            self.width - other.width,
            self.height - other.height,
        ]
        .into_iter()
        .all(|n| n.abs() <= 1.)
    }
}

impl Half {
    fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Across,
            Self::Top | Self::Bottom => Axis::Down,
        }
    }
    fn first(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

#[derive(Default, Debug)]
enum Tile {
    #[default]
    Empty,
    Window(Id),
    Split {
        axis: Axis,
        ratio: f64,
        children: Box<[Self; 2]>,
    },
}

impl Tile {
    fn pair(axis: Axis, children: [Self; 2]) -> Self {
        Self::Split {
            axis,
            ratio: 0.5,
            children: Box::new(children),
        }
    }

    fn contains(&self, id: Id) -> bool {
        match self {
            Self::Empty => false,
            Self::Window(w) => *w == id,
            Self::Split { children, .. } => children.iter().any(|c| c.contains(id)),
        }
    }

    fn remove(&mut self, id: Id) -> bool {
        match self {
            Self::Window(w) if *w == id => {
                *self = Self::Empty;
                true
            }
            Self::Split { children, .. } => {
                let Some(i) = children.iter_mut().position(|c| c.remove(id)) else {
                    return false;
                };
                if matches!(children[i], Self::Empty) {
                    *self = std::mem::take(&mut children[1 - i]);
                }
                true
            }
            _ => false,
        }
    }

    fn insert(&mut self, at: Id, next: Id, axis: Axis) -> bool {
        match self {
            Self::Empty => {
                *self = Self::Window(next);
                true
            }
            Self::Window(w) if *w == at => {
                *self = Self::pair(axis, [Self::Window(at), Self::Window(next)]);
                true
            }
            Self::Split { children, .. } => children.iter_mut().any(|c| c.insert(at, next, axis)),
            _ => false,
        }
    }

    fn visible(&self, visible: &HashMap<Id, Minimum>) -> Option<Minimum> {
        match self {
            Self::Empty => Some(Minimum::default()),
            Self::Window(id) => visible.get(id).copied(),
            Self::Split { axis, children, .. } => {
                match (children[0].visible(visible), children[1].visible(visible)) {
                    (Some(a), Some(b)) => Some(match axis {
                        Axis::Across => Minimum {
                            width: a.width + b.width,
                            height: a.height.max(b.height),
                        },
                        Axis::Down => Minimum {
                            width: a.width.max(b.width),
                            height: a.height + b.height,
                        },
                    }),
                    (a, b) => a.or(b),
                }
            }
        }
    }

    fn frames(
        &self,
        area: Frame,
        visible: &HashMap<Id, Minimum>,
        out: &mut Vec<(Id, Frame)>,
    ) -> Option<()> {
        match self {
            Self::Window(id) if visible.contains_key(id) => out.push((*id, area)),
            Self::Split {
                axis,
                ratio,
                children,
            } => {
                let [a, b] = children.as_ref();
                match (a.visible(visible), b.visible(visible)) {
                    (Some(ma), Some(mb)) => {
                        let (first, second) = area.split(*axis, *ratio, ma, mb)?;
                        a.frames(first, visible, out)?;
                        b.frames(second, visible, out)?;
                    }
                    (Some(_), None) => a.frames(area, visible, out)?,
                    (None, Some(_)) => b.frames(area, visible, out)?,
                    _ => {}
                }
            }
            _ => {}
        }
        Some(())
    }

    fn adjust(&mut self, id: Id, area: Frame, change: &Resize) -> bool {
        let Self::Split {
            axis,
            ratio,
            children,
        } = self
        else {
            return false;
        };
        let [a, b] = children.as_mut();
        let (Some(ma), Some(mb)) = (a.visible(change.windows), b.visible(change.windows)) else {
            return a.adjust(id, area, change) || b.adjust(id, area, change);
        };
        let Some((first, second)) = area.split(*axis, *ratio, ma, mb) else {
            return false;
        };
        let leading = a.contains(id);
        let child = if leading { a } else { b };
        let child_area = if leading { first } else { second };
        if !child.contains(id) {
            return false;
        }
        if child.adjust(id, child_area, change) {
            return true;
        }
        let edge = |rect: Frame| match axis {
            Axis::Across => {
                if leading {
                    rect.x + rect.width
                } else {
                    rect.x
                }
            }
            Axis::Down => {
                if leading {
                    rect.y + rect.height
                } else {
                    rect.y
                }
            }
        };
        if (edge(change.old) - edge(child_area)).abs() > 1.
            || (edge(change.new) - edge(change.old)).abs() <= 1.
        {
            return false;
        }
        let (start, length) = match axis {
            Axis::Across => (area.x, area.width),
            Axis::Down => (area.y, area.height),
        };
        let portion = (edge(change.new) - start) / length;
        if !(0. < portion && portion < 1.) {
            return false;
        }
        *ratio = portion;
        true
    }
}

struct Resize<'a> {
    old: Frame,
    new: Frame,
    windows: &'a HashMap<Id, Minimum>,
}

#[derive(Default, Debug)]
pub struct Layout {
    root: Tile,
    reserved: Option<(Id, Half)>,
    pub minimums: HashMap<Id, Minimum>,
    pub detached: HashSet<Id>,
}

impl Layout {
    pub fn forget(&mut self, id: Id) {
        self.root.remove(id);
        self.detached.remove(&id);
        self.minimums.remove(&id);
        if self
            .reserved
            .is_some_and(|(w, _)| w == id || matches!(self.root, Tile::Window(_)))
        {
            self.reserved = None
        }
    }

    pub fn add(&mut self, id: Id, area: Frame) {
        if self.detached.contains(&id) {
            return;
        }
        self.minimums.entry(id).or_default();
        if self.root.contains(id) {
            return;
        }
        let primary = self.reserved.map(|(id, _)| id);
        let (at, target) = self
            .plan(area)
            .unwrap_or_default()
            .into_iter()
            .filter(|(w, _)| Some(*w) != primary)
            .max_by(|(_, a), (_, b)| (a.width * a.height).total_cmp(&(b.width * b.height)))
            .unwrap_or((id, area));
        let axis = if target.width >= target.height {
            Axis::Across
        } else {
            Axis::Down
        };
        if !self.root.insert(at, id, axis) {
            self.root = Tile::pair(axis, [std::mem::take(&mut self.root), Tile::Window(id)]);
        }
    }

    pub fn snap(&mut self, id: Id, side: Half) {
        self.detached.remove(&id);
        self.minimums.entry(id).or_default();
        if self.reserved == Some((id, side))
            && let Tile::Split { ratio, .. } = &mut self.root
        {
            *ratio = 0.5;
            return;
        }
        self.root.remove(id);
        let mut pair = [Tile::Window(id), std::mem::take(&mut self.root)];
        if !side.first() {
            pair.swap(0, 1)
        }
        self.root = Tile::pair(side.axis(), pair);
        self.reserved = Some((id, side));
    }

    pub fn edit(&mut self, id: Id, area: Frame, old: Frame, new: Frame) {
        if old.near(new) || self.detached.contains(&id) {
            return;
        }
        if (new.width - old.width).abs() <= 1. && (new.height - old.height).abs() <= 1. {
            self.forget(id);
            self.detached.insert(id);
        } else {
            self.root.adjust(
                id,
                area,
                &Resize {
                    old,
                    new,
                    windows: &self.minimums,
                },
            );
        }
    }

    pub fn plan(&self, area: Frame) -> Option<Vec<(Id, Frame)>> {
        let mut placements = Vec::new();
        if let Some(min) = self.root.visible(&self.minimums)
            && (min.width > area.width || min.height > area.height)
        {
            return None;
        }
        self.root.frames(area, &self.minimums, &mut placements)?;
        Some(placements)
    }
}

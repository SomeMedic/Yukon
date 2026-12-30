use super::*;

const WIDTH: f32 = 7. * space::HUGE;
const HEIGHT: f32 = 3. * space::HUGE;
const GUTTER: f32 = space::L;
const GAP: f32 = space::HUGE;
const HEADING: f32 = space::HUGE + space::S;
pub(super) const MAX: f32 = 2.5;
pub(super) const STEP: f32 = 1.25;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Pose {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Pose {
    pub fn project(self, area: Rect) -> Rect {
        Rect::new(
            self.x + area.x * self.zoom,
            self.y + area.y * self.zoom,
            area.w * self.zoom,
            area.h * self.zoom,
        )
    }

    pub fn magnify(self, factor: f32, anchor: (f32, f32), scene: &Scene, view: Rect) -> Self {
        if !factor.is_finite() || factor <= 0. || !anchor.0.is_finite() || !anchor.1.is_finite() {
            return self;
        }
        let zoom = (self.zoom * factor).clamp(scene.minimum(view), MAX);
        let ratio = zoom / self.zoom;
        Self {
            zoom,
            x: anchor.0 + (self.x - anchor.0) * ratio,
            y: anchor.1 + (self.y - anchor.1) * ratio,
        }
        .bounded(scene, view)
    }

    pub fn bounded(mut self, scene: &Scene, view: Rect) -> Self {
        let span = |position: f32, length: f32, size: f32| {
            let margin = (length * 0.5).min(size * 0.5).min(space::HUGE + space::L);
            let min = margin - size;
            position.clamp(min, (length - margin).max(min))
        };
        self.x = span(self.x, view.w, scene.w * self.zoom);
        self.y = span(self.y, view.h, scene.h * self.zoom);
        self
    }

    pub fn reveal(mut self, index: usize, scene: &Scene, view: Rect) -> Self {
        let Some(tile) = scene.slots.get(index) else {
            return self;
        };
        let rect = self.project(*tile);
        let shift = |start: f32, size: f32, viewport: f32| {
            let inset = space::L;
            if size > viewport - 2. * inset {
                (viewport - size) * 0.5 - start
            } else {
                start.clamp(inset, (viewport - inset - size).max(inset)) - start
            }
        };
        self.x += shift(rect.x, rect.w, view.w);
        self.y += shift(rect.y, rect.h, view.h);
        self
    }
}

pub(super) struct Lane {
    pub kind: SpatialKind,
    pub count: usize,
    pub bounds: Rect,
}

#[derive(Default)]
pub(super) struct Scene {
    pub slots: Vec<Rect>,
    pub groups: Vec<Lane>,
    w: f32,
    h: f32,
}

impl Scene {
    pub fn build(items: &[SpatialItem], tall: bool) -> Self {
        let mut scene = Self {
            slots: vec![Rect::default(); items.len()],
            ..Self::default()
        };
        let target_rows =
            ((items.len() as f32 * WIDTH / HEIGHT / 1.75).sqrt().ceil() as usize).max(1);
        let portrait_cols =
            ((items.len() as f32 * HEIGHT / WIDTH * 0.67).sqrt().ceil() as usize).max(1);
        let tile_width = if tall { 11. * space::HUGE } else { WIDTH };
        for kind in [SpatialKind::Tab, SpatialKind::Document, SpatialKind::Note] {
            let group = items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.kind == kind);
            let count = group.clone().count();
            if count == 0 {
                continue;
            }
            let columns = if tall {
                count.min(portrait_cols)
            } else {
                count.div_ceil(target_rows)
            };
            let rows = count.div_ceil(columns);
            let width = columns as f32 * (tile_width + GUTTER) - GUTTER;
            let height = HEADING + rows as f32 * (HEIGHT + GUTTER) - GUTTER;
            let gap = if scene.groups.is_empty() { 0. } else { GAP };
            let x = if tall { 0. } else { scene.w + gap };
            let y = if tall { scene.h + gap } else { 0. };
            for (position, (index, _)) in group.enumerate() {
                scene.slots[index] = Rect::new(
                    x + (position % columns) as f32 * (tile_width + GUTTER),
                    y + HEADING + (position / columns) as f32 * (HEIGHT + GUTTER),
                    tile_width,
                    HEIGHT,
                );
            }
            scene.groups.push(Lane {
                kind,
                count,
                bounds: Rect::new(x, y, width, HEADING - space::XS),
            });
            scene.w = scene.w.max(x + width);
            scene.h = scene.h.max(y + height);
        }
        scene
    }

    pub fn fit(&self, view: Rect) -> f32 {
        let width = (view.w - 2. * space::XL).max(1.);
        let height = (view.h - 2. * space::XL).max(1.);
        (width / self.w.max(1.))
            .min(height / self.h.max(1.))
            .min(MAX)
    }

    pub fn minimum(&self, view: Rect) -> f32 {
        self.fit(view).min(0.25)
    }

    pub fn centered(&self, view: Rect, zoom: f32) -> Pose {
        Pose {
            x: (view.w - self.w * zoom) * 0.5,
            y: (view.h - self.h * zoom) * 0.5,
            zoom,
        }
    }

    pub fn neighbor(&self, selected: usize, dir: (f32, f32)) -> usize {
        let Some(origin) = self.slots.get(selected) else {
            return selected;
        };
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let dx = r.x - origin.x;
                let dy = r.y - origin.y;
                let forward = dx * dir.0 + dy * dir.1;
                let side = (dy * dir.0 - dx * dir.1).abs();
                (forward > 0.).then_some((i, forward + 2. * side))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(selected, |(i, _)| i)
    }
}

#[derive(Default)]
pub(super) struct Atlas {
    wide: Scene,
    tall: Scene,
}

impl Atlas {
    pub fn build(items: &[SpatialItem]) -> Self {
        Self {
            wide: Scene::build(items, false),
            tall: Scene::build(items, true),
        }
    }

    pub fn choose(&self, view: Rect) -> (&Scene, bool) {
        let tall = self.tall.fit(view) > self.wide.fit(view);
        (if tall { &self.tall } else { &self.wide }, tall)
    }
}

pub(super) fn intersects(r: Rect, view: Rect) -> bool {
    r.x < view.w && r.y < view.h && r.bottom() > 0. && r.right() > 0.
}

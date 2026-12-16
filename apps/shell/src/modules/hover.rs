use std::time::{Duration, Instant};

use norbanner_core::geom::Rect;

use super::Edge;

pub const CLOSE_GRACE: Duration = Duration::from_millis(200);
pub const CORRIDOR_MARGIN: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct CloseGrace {
    deadline: Option<Instant>,
}

impl CloseGrace {
    pub fn update(&mut self, open: bool, active: bool, now: Instant) -> bool {
        if active {
            self.deadline = None;
            return true;
        }
        if !open {
            self.deadline = None;
            return false;
        }

        let deadline = *self.deadline.get_or_insert(now + CLOSE_GRACE);
        if now >= deadline {
            self.deadline = None;
            false
        } else {
            true
        }
    }

    pub fn deadline(self) -> Option<Instant> {
        self.deadline
    }

    pub fn clear(&mut self) {
        self.deadline = None;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HoverCloses {
    pub dashboard: CloseGrace,
    pub osd: CloseGrace,
    pub tray: CloseGrace,
    pub session: CloseGrace,
    pub windows: CloseGrace,
    pub folder: CloseGrace,
}

impl HoverCloses {
    pub fn clear(&mut self) {
        self.dashboard.clear();
        self.osd.clear();
        self.tray.clear();
        self.session.clear();
        self.windows.clear();
        self.folder.clear();
    }

    pub fn next_deadline(self) -> Option<Instant> {
        [
            self.dashboard.deadline(),
            self.osd.deadline(),
            self.tray.deadline(),
            self.session.deadline(),
            self.windows.deadline(),
            self.folder.deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

pub fn reaches_panel(
    point: (f32, f32),
    panel: Rect,
    anchor: Option<Rect>,
    edge: Edge,
    margin: f32,
) -> bool {
    if panel.contains(point.0, point.1) {
        return true;
    }
    anchor.is_some_and(|anchor| corridor_contains(point, anchor, panel, edge, margin))
}

pub fn corridor_contains(
    point: (f32, f32),
    anchor: Rect,
    panel: Rect,
    edge: Edge,
    margin: f32,
) -> bool {
    let points = match edge {
        Edge::Right => [
            (anchor.x, anchor.y),
            (anchor.x, anchor.bottom()),
            (panel.right(), panel.bottom()),
            (panel.right(), panel.y),
        ],
        Edge::Left => [
            (anchor.right(), anchor.y),
            (anchor.right(), anchor.bottom()),
            (panel.x, panel.bottom()),
            (panel.x, panel.y),
        ],
        Edge::Top => [
            (anchor.x, anchor.bottom()),
            (anchor.right(), anchor.bottom()),
            (panel.right(), panel.y),
            (panel.x, panel.y),
        ],
        Edge::Bottom => [
            (anchor.x, anchor.y),
            (anchor.right(), anchor.y),
            (panel.right(), panel.bottom()),
            (panel.x, panel.bottom()),
        ],
    };

    if in_convex_quad(point, points) {
        return true;
    }

    let margin_squared = margin.max(0.0).powi(2);
    (0..points.len()).any(|i| {
        let start = points[i];
        let end = points[(i + 1) % points.len()];
        distance_to_segment_squared(point, start, end) <= margin_squared
    })
}

fn in_convex_quad(point: (f32, f32), vertices: [(f32, f32); 4]) -> bool {
    let mut positive = false;
    let mut negative = false;
    let mut twice_area = 0.0;
    for i in 0..vertices.len() {
        let a = vertices[i];
        let b = vertices[(i + 1) % vertices.len()];
        twice_area += a.0 * b.1 - a.1 * b.0;
        let cross = (b.0 - a.0) * (point.1 - a.1) - (b.1 - a.1) * (point.0 - a.0);
        positive |= cross > f32::EPSILON;
        negative |= cross < -f32::EPSILON;
        if positive && negative {
            return false;
        }
    }
    twice_area.abs() > f32::EPSILON
}

fn distance_to_segment_squared(point: (f32, f32), start: (f32, f32), end: (f32, f32)) -> f32 {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f32::EPSILON {
        return (point.0 - start.0).powi(2) + (point.1 - start.1).powi(2);
    }
    let t =
        (((point.0 - start.0) * dx + (point.1 - start.1) * dy) / length_squared).clamp(0.0, 1.0);
    let nearest = (start.0 + t * dx, start.1 + t * dy);
    (point.0 - nearest.0).powi(2) + (point.1 - nearest.1).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_pointer_path_connects_anchor_and_panel_on_each_edge() {
        let cases = [
            (
                Edge::Right,
                Rect::new(200.0, 20.0, 40.0, 40.0),
                Rect::new(100.0, 100.0, 60.0, 80.0),
                (180.0, 90.0),
            ),
            (
                Edge::Left,
                Rect::new(0.0, 20.0, 40.0, 40.0),
                Rect::new(80.0, 100.0, 60.0, 80.0),
                (60.0, 90.0),
            ),
            (
                Edge::Top,
                Rect::new(180.0, 0.0, 40.0, 40.0),
                Rect::new(80.0, 80.0, 60.0, 80.0),
                (150.0, 60.0),
            ),
            (
                Edge::Bottom,
                Rect::new(180.0, 200.0, 40.0, 40.0),
                Rect::new(80.0, 100.0, 60.0, 80.0),
                (150.0, 180.0),
            ),
        ];

        for (edge, anchor, panel, point) in cases {
            assert!(
                reaches_panel(point, panel, Some(anchor), edge, CORRIDOR_MARGIN),
                "pointer should reach a panel across {edge:?}"
            );
        }
    }

    #[test]
    fn corridor_has_a_small_margin_and_rejects_points_outside_its_path() {
        let anchor = Rect::new(200.0, 20.0, 40.0, 40.0);
        let panel = Rect::new(100.0, 100.0, 60.0, 80.0);

        assert!(corridor_contains(
            (180.0, 90.0),
            anchor,
            panel,
            Edge::Right,
            CORRIDOR_MARGIN
        ));
        assert!(corridor_contains(
            (182.0, 89.0),
            anchor,
            panel,
            Edge::Right,
            CORRIDOR_MARGIN
        ));
        assert!(!corridor_contains(
            (180.0, 190.0),
            anchor,
            panel,
            Edge::Right,
            CORRIDOR_MARGIN
        ));
    }

    #[test]
    fn a_degenerate_corridor_does_not_extend_beyond_its_edge() {
        let anchor = Rect::new(140.0, 20.0, 40.0, 40.0);
        let panel = Rect::new(80.0, 20.0, 60.0, 40.0);

        assert!(corridor_contains(
            (140.0, 60.0),
            anchor,
            panel,
            Edge::Right,
            CORRIDOR_MARGIN
        ));
        assert!(!corridor_contains(
            (140.0, 1000.0),
            anchor,
            panel,
            Edge::Right,
            CORRIDOR_MARGIN
        ));
    }

    #[test]
    fn logical_corridor_is_consistent_across_dpi_scales() {
        let anchor = Rect::new(200.0, 20.0, 40.0, 40.0);
        let panel = Rect::new(100.0, 100.0, 60.0, 80.0);
        let point = (180.0, 90.0);

        for scale in [1.0, 1.25, 1.5, 2.0] {
            let physical_anchor = anchor.scale(scale);
            let physical_panel = panel.scale(scale);
            let physical_point = (point.0 * scale, point.1 * scale);
            let logical_anchor = Rect::new(
                physical_anchor.x / scale,
                physical_anchor.y / scale,
                physical_anchor.w / scale,
                physical_anchor.h / scale,
            );
            let logical_panel = Rect::new(
                physical_panel.x / scale,
                physical_panel.y / scale,
                physical_panel.w / scale,
                physical_panel.h / scale,
            );

            assert!(corridor_contains(
                (physical_point.0 / scale, physical_point.1 / scale),
                logical_anchor,
                logical_panel,
                Edge::Right,
                CORRIDOR_MARGIN
            ));
        }
    }

    #[test]
    fn close_grace_cancels_when_pointer_returns_to_a_valid_region() {
        let now = Instant::now();
        let mut close = CloseGrace::default();

        assert!(close.update(true, false, now));
        assert_eq!(close.deadline(), Some(now + CLOSE_GRACE));
        assert!(close.update(true, true, now + Duration::from_millis(80)));
        assert_eq!(close.deadline(), None);
        assert!(close.update(true, false, now + Duration::from_millis(100)));
        assert_eq!(close.deadline(), Some(now + Duration::from_millis(300)));
    }

    #[test]
    fn cancelling_a_close_removes_it_from_the_next_timer_deadline() {
        let now = Instant::now();
        let mut closes = HoverCloses::default();

        assert!(closes.osd.update(true, false, now));
        assert_eq!(closes.next_deadline(), Some(now + CLOSE_GRACE));
        assert!(
            closes
                .osd
                .update(true, true, now + Duration::from_millis(80))
        );
        assert_eq!(closes.next_deadline(), None);
    }

    #[test]
    fn close_grace_expires_after_a_definitive_pointer_exit() {
        let now = Instant::now();
        let mut close = CloseGrace::default();

        assert!(close.update(true, false, now));
        assert!(!close.update(true, false, now + CLOSE_GRACE));
        assert_eq!(close.deadline(), None);
        assert!(!close.update(false, false, now + CLOSE_GRACE));
    }

    #[test]
    fn dragging_keeps_a_panel_open_and_cancels_its_close_deadline() {
        let now = Instant::now();
        let mut close = CloseGrace::default();

        assert!(close.update(true, false, now));
        assert!(close.update(true, true, now + Duration::from_millis(500)));
        assert_eq!(close.deadline(), None);
        assert!(close.update(true, false, now + Duration::from_millis(600)));
        assert!(!close.update(true, false, now + Duration::from_millis(800)));
    }
}

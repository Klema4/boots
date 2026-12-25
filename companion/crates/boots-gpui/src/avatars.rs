use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::Location;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Hsla, IntoElement, MouseMoveEvent, PathBuilder, Pixels, Point, RenderOnce, Styled,
    Task, Window, canvas, point, px, rgb,
};

mod shapes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlobShape {
    Circle,
    Cloud,
    RoundedSquare,
    Diamond,
    Flower,
    Heart,
    Scallop,
    Drop,
    Pill,
    Triangle,
    Dome,
    Star,
    Hexagon,
}

impl BlobShape {
    pub const ALL: [BlobShape; 13] = [
        BlobShape::Circle,
        BlobShape::Cloud,
        BlobShape::RoundedSquare,
        BlobShape::Diamond,
        BlobShape::Flower,
        BlobShape::Heart,
        BlobShape::Scallop,
        BlobShape::Drop,
        BlobShape::Pill,
        BlobShape::Triangle,
        BlobShape::Dome,
        BlobShape::Star,
        BlobShape::Hexagon,
    ];

    pub fn as_slug(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Cloud => "cloud",
            Self::RoundedSquare => "rounded_square",
            Self::Diamond => "diamond",
            Self::Flower => "flower",
            Self::Heart => "heart",
            Self::Scallop => "scallop",
            Self::Drop => "drop",
            Self::Pill => "pill",
            Self::Triangle => "triangle",
            Self::Dome => "dome",
            Self::Star => "star",
            Self::Hexagon => "hexagon",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "circle" | "orb" => Some(Self::Circle),
            "cloud" => Some(Self::Cloud),
            "rounded_square" | "square" | "cushion" | "teal_cushion" => Some(Self::RoundedSquare),
            "diamond" => Some(Self::Diamond),
            "flower" => Some(Self::Flower),
            "heart" => Some(Self::Heart),
            "scallop" => Some(Self::Scallop),
            "drop" => Some(Self::Drop),
            "pill" => Some(Self::Pill),
            "triangle" => Some(Self::Triangle),
            "dome" => Some(Self::Dome),
            "star" => Some(Self::Star),
            "hexagon" => Some(Self::Hexagon),
            _ => None,
        }
    }

    pub fn from_bot(shape_opt: Option<&str>, id: &str, fallback_index: usize) -> Self {
        if let Some(slug) = shape_opt.and_then(Self::from_slug) {
            return slug;
        }
        const DEFAULTS: [BlobShape; 6] = [
            BlobShape::Hexagon,
            BlobShape::RoundedSquare,
            BlobShape::Circle,
            BlobShape::Flower,
            BlobShape::Dome,
            BlobShape::Triangle,
        ];
        if fallback_index < DEFAULTS.len() {
            return DEFAULTS[fallback_index];
        }
        let mut h: usize = 5381;
        for b in id.bytes() {
            h = h.wrapping_mul(33).wrapping_add(usize::from(b));
        }
        Self::ALL[h % Self::ALL.len()]
    }
}

pub const BOT_COLOR_SWATCHES: [&str; 11] = [
    "#f4f4f5", // White
    "#a17a55", // Warm bronze
    "#ff3546", // Coral red
    "#ff690d", // Deep orange
    "#ff9310", // Amber
    "#10c96f", // Emerald green
    "#11bca6", // Teal
    "#2086ff", // Sky blue
    "#9353f8", // Violet
    "#ec3589", // Pink
    "#8e8e93", // Slate gray
];

#[derive(Clone, Copy, PartialEq)]
pub enum AvatarMotion {
    Static,
    Sidebar,
    Upright,
    Picker,
    Idle,
    Active,
    Sleepy,
}

#[derive(IntoElement)]
pub struct Avatar {
    shape: BlobShape,
    color: Hsla,
    size: f32,
    motion: AvatarMotion,
    outline: Option<Hsla>,
    id: &'static Location<'static>,
}

impl Avatar {
    #[track_caller]
    pub fn new(shape: BlobShape, color: Hsla, size: f32, motion: AvatarMotion) -> Self {
        Self {
            shape,
            color,
            size,
            motion,
            outline: None,
            id: Location::caller(),
        }
    }

    pub fn outlined(mut self, color: Hsla) -> Self {
        self.outline = Some(color);
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = self.size;
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                if !window.content_mask().bounds.intersects(&bounds) {
                    return;
                }
                let pose = self.pose(bounds, hitbox, window, cx);
                self.paint(bounds, pose, window);
            },
        )
        .size(px(size))
        .flex_shrink_0()
    }
}

// Normalized gaze in screen coordinates. The head follows more slowly than the eyes.
#[derive(Clone, Copy)]
struct Pose {
    x: f32,
    y: f32,
    turn: f32,
    perk: f32,
    blink: f32,
    bob: f32,
}

impl Pose {
    fn looking_at(mut self, dx: f32, dy: f32, size: f32) -> Self {
        // Keep the direction at the corners while limiting travel to the face.
        let radius = (size * 0.46).max(dx.hypot(dy));
        self.x = dx / radius;
        self.y = dy / radius;
        self.turn = self.x;
        self.perk = 1.;
        self
    }

    fn rest(shape: BlobShape, motion: AvatarMotion) -> Self {
        let (x, y) = if motion != AvatarMotion::Sidebar {
            (0., 0.)
        } else {
            match shape {
                BlobShape::Circle => (0.82, -0.84),
                BlobShape::Cloud | BlobShape::Scallop => (0.30, -0.18),
                BlobShape::Pill | BlobShape::Triangle => (0.56, -0.64),
                BlobShape::Drop | BlobShape::Heart => (0.38, -0.34),
                _ => (0.48, -0.41),
            }
        };
        Self {
            x,
            y,
            turn: x,
            perk: 0.,
            blink: 0.,
            bob: 0.,
        }
    }
}

struct MotionState {
    pose: Pose,
    updated: Instant,
    started: Instant,
    blink_at: Instant,
    interval: Duration,
    wake: Option<(Instant, Task<()>)>,
}

impl MotionState {
    fn new(now: Instant, id: &gpui::GlobalElementId, pose: Pose) -> Self {
        // Stagger different instances even when they share the same shape.
        let mut hash = DefaultHasher::new();
        id.hash(&mut hash);
        let seed = hash.finish();
        Self {
            pose,
            updated: now,
            started: now,
            blink_at: now + Duration::from_millis(1000 + seed % 3800),
            interval: Duration::from_millis(3200 + (seed >> 16) % 2700),
            wake: None,
        }
    }

    // At rest, wake once for the next blink instead of repainting the chat continuously.
    fn wake_at(&mut self, time: Instant, now: Instant, window: &Window, cx: &App) {
        if let Some((due, _)) = &self.wake
            && now < *due
            && *due <= time
        {
            return;
        }
        let view = window.current_view();
        let wake = window.spawn(cx, async move |cx| {
            cx.background_executor()
                .timer(time.saturating_duration_since(Instant::now()))
                .await;
            let _ = cx.update(|_, cx| cx.notify(view));
        });
        self.wake = Some((time, wake));
    }

    fn animate(&mut self, target: Pose, motion: AvatarMotion, window: &Window, cx: &App) -> Pose {
        let now = Instant::now();
        let dt = (now - self.updated).as_secs_f32().min(0.033);
        self.updated = now;
        let mut moving = false;
        let mut approach = |value: &mut f32, goal: f32, rate: f32| {
            let delta = goal - *value;
            if delta.abs() < 0.004 {
                *value = goal;
            } else {
                *value += delta * (1. - (-rate * dt).exp());
                moving = true;
            }
        };
        approach(&mut self.pose.x, target.x, 23.);
        approach(&mut self.pose.y, target.y, 23.);
        approach(&mut self.pose.turn, target.turn, 11.);
        approach(&mut self.pose.perk, target.perk, 15.);

        let mut pose = self.pose;
        if matches!(
            motion,
            AvatarMotion::Upright | AvatarMotion::Idle | AvatarMotion::Active
        ) || target.perk > 0.1
        {
            if let Some(elapsed) = now.checked_duration_since(self.blink_at) {
                let t = elapsed.as_secs_f32();
                if t < 0.165 {
                    // Fast downstroke, a short hold and a softer reopening.
                    pose.blink = smooth(t / 0.055) * (1. - smooth((t - 0.075) / 0.09));
                    moving = true;
                } else {
                    self.blink_at = now + self.interval;
                }
            }
            if motion == AvatarMotion::Active {
                let phase = (now - self.started).as_secs_f32() * 2.4;
                pose.bob = 0.45 * phase.sin();
                pose.turn += 0.10 * phase.cos();
            }
            if !moving {
                let wake = if motion == AvatarMotion::Active {
                    self.blink_at.min(now + Duration::from_millis(33))
                } else {
                    self.blink_at
                };
                self.wake_at(wake, now, window, cx);
            }
        } else {
            self.wake = None;
        }
        if moving {
            window.request_animation_frame();
        }
        pose
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Avatar {
    fn pose(
        &self,
        bounds: Bounds<Pixels>,
        hitbox: gpui::Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) -> Pose {
        let rest = Pose::rest(self.shape, self.motion);
        if self.motion == AvatarMotion::Sleepy {
            return Pose {
                x: 0.,
                y: 0.13,
                turn: 0.,
                blink: 1.,
                ..rest
            };
        }
        if self.motion == AvatarMotion::Static || cx.reduce_motion() || !window.is_window_active() {
            return rest;
        }

        let center = bounds.center();
        let pointer = window.mouse_position();
        let hovered = window.is_window_hovered() && hitbox.is_hovered(window);
        let view = window.current_view();
        window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && (hovered || bounds.contains(&ev.position)) {
                cx.notify(view);
            }
        });

        let target = if hovered {
            rest.looking_at(
                (pointer.x - center.x).as_f32(),
                (pointer.y - center.y).as_f32(),
                self.size,
            )
        } else {
            rest
        };

        // The parent row or picker cell scopes this id. Color and shape edits retain the gaze.
        window.with_global_id(self.id.into(), |id, window| {
            window.with_element_state(id, |state: Option<MotionState>, window| {
                let mut state = state.unwrap_or_else(|| MotionState::new(Instant::now(), id, rest));
                (state.animate(target, self.motion, window, cx), state)
            })
        })
    }

    fn head_angle(&self, pose: Pose, shape_tilt: f32) -> f32 {
        let tilt = if matches!(self.motion, AvatarMotion::Upright | AvatarMotion::Picker) {
            0.
        } else {
            shape_tilt.to_radians()
        };
        let nod = -0.10 * (pose.turn - Pose::rest(self.shape, self.motion).turn);
        tilt + nod
    }

    fn paint(&self, bounds: Bounds<Pixels>, pose: Pose, window: &mut Window) {
        let silhouette = self.shape.silhouette();
        let scale = self.size / 64.;
        let center = bounds.center();
        let (sin, cos) = self.head_angle(pose, silhouette.tilt).sin_cos();
        let lift = 1.35 * pose.bob - 0.6 * pose.blink;
        let stretch = 0.025 * pose.perk + 0.018 * pose.bob - 0.018 * pose.blink;
        let project =
            |x: f32, y: f32| point(center.x + px(scale * x), center.y + px(scale * (y - lift)));
        let rotate = |x: f32, y: f32| {
            let x = x - 32.;
            let y = y - 32.;
            (
                (cos * x - sin * y) * (1. - stretch),
                (sin * x + cos * y) * (1. + stretch),
            )
        };
        let contour = |mut path: PathBuilder| {
            let at = |x, y| {
                let (x, y) = rotate(x, y);
                project(x, y)
            };
            let last = silhouette.curves.last().unwrap();
            path.move_to(at(last[4], last[5]));
            for &[ax, ay, bx, by, x, y] in silhouette.curves {
                path.cubic_bezier_to(at(x, y), at(ax, ay), at(bx, by));
            }
            path.close();
            path.build()
        };
        if let Some(color) = self.outline
            && let Ok(path) = contour(PathBuilder::stroke(px(6.)))
        {
            window.paint_path(path, color);
        }
        if let Ok(path) = contour(PathBuilder::fill()) {
            window.paint_path(path, self.color);
        }

        let (cx, cy) = rotate(silhouette.face.0, silhouette.face.1);
        let sleepy = self.motion == AvatarMotion::Sleepy;
        let gaze = match self.shape {
            BlobShape::Diamond | BlobShape::Star | BlobShape::Triangle | BlobShape::Heart => 0.78,
            _ => 1.,
        };
        let cx = cx + 10.5 * pose.x * gaze;
        let cy = cy + 8.5 * pose.y * gaze;
        let angle = if sleepy || self.motion != AvatarMotion::Sidebar {
            0.
        } else {
            (-0.18 - 0.38 * pose.turn + 0.14 * silhouette.tilt.to_radians()) * (1. - pose.perk)
        };
        let (sin, cos) = angle.sin_cos();
        let mut eyes = PathBuilder::fill();
        for side in [-1., 1.] {
            // Foreshorten only the far eye as it rounds the side of the face.
            let far = (side * pose.x).max(0.);
            let offset = side * (6.6 - 1.05 * pose.x.abs());
            let at = |x: f32, y: f32| {
                let x = x + offset;
                project(cx + x * cos - y * sin, cy + x * sin + y * cos)
            };
            let width = 6.35 * (1. - 0.32 * far) + 1.55 * pose.blink;
            let open = 14.2 * (1. - 0.10 * far) + 1.6 * pose.perk;
            let height = open + (2.9 - open) * pose.blink;
            draw_eye(&mut eyes, at, width, height, sleepy);
        }
        if let Ok(path) = eyes.build() {
            let ink = if self.color.l < 0.24 {
                0xf6f6f6
            } else {
                0x101010
            };
            window.paint_path(path, rgb(ink));
        }
    }
}

/// A capsule about its own center, including when its height falls below its width.
/// Sleeping eyes bow gently down instead of looking like a paused blink.
fn draw_eye(
    path: &mut PathBuilder,
    at: impl Fn(f32, f32) -> Point<Pixels>,
    width: f32,
    height: f32,
    sleepy: bool,
) {
    let x = width * 0.5;
    let y = height * 0.5;
    if sleepy {
        path.move_to(at(-x, -y));
        path.curve_to(at(x, -y), at(0., 1.5));
        path.cubic_bezier_to(at(x, y), at(x + 1.8, -y - 1.), at(x + 2.4, y - 1.));
        path.curve_to(at(-x, y), at(0., 4.5));
        path.cubic_bezier_to(at(-x, -y), at(-x - 2.4, y - 1.), at(-x - 1.8, -y - 1.));
    } else {
        let r = x.min(y);
        let k = r * 0.552285;
        path.move_to(at(x - r, -y));
        path.cubic_bezier_to(at(x, -y + r), at(x - r + k, -y), at(x, -y + r - k));
        path.line_to(at(x, y - r));
        path.cubic_bezier_to(at(x - r, y), at(x, y - r + k), at(x - r + k, y));
        path.line_to(at(-x + r, y));
        path.cubic_bezier_to(at(-x, y - r), at(-x + r - k, y), at(-x, y - r + k));
        path.line_to(at(-x, -y + r));
        path.cubic_bezier_to(at(-x + r, -y), at(-x, -y + r - k), at(-x + r - k, -y));
    }
    path.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_workspace_rows_keep_their_side_glance() {
        for shape in BlobShape::ALL {
            for mode in [
                AvatarMotion::Upright,
                AvatarMotion::Idle,
                AvatarMotion::Active,
                AvatarMotion::Picker,
                AvatarMotion::Static,
            ] {
                let pose = Pose::rest(shape, mode);
                assert_eq!((pose.x, pose.y, pose.turn), (0., 0., 0.));
            }
            let row = Pose::rest(shape, AvatarMotion::Sidebar);
            assert!(row.x > 0. && row.y < 0.);
        }
    }

    #[test]
    fn pinned_and_preview_avatars_rest_upright_and_still_follow_the_pointer() {
        for shape in BlobShape::ALL {
            let tilt = shape.silhouette().tilt;
            for motion in [AvatarMotion::Upright, AvatarMotion::Picker] {
                let avatar = Avatar::new(shape, Hsla::default(), 60., motion);
                let rest = Pose::rest(shape, motion);
                assert_eq!(avatar.head_angle(rest, tilt), 0.);
                assert!(avatar.head_angle(rest.looking_at(20., 0., 60.), tilt) < 0.);
            }

            let row = Avatar::new(shape, Hsla::default(), 36., AvatarMotion::Sidebar);
            assert_eq!(
                row.head_angle(Pose::rest(shape, row.motion), tilt),
                tilt.to_radians()
            );
        }
    }

    #[test]
    fn hover_tracks_the_pointer_from_center_to_corner() {
        let row = Pose::rest(BlobShape::Circle, AvatarMotion::Sidebar);
        let center = row.looking_at(0., 0., 36.);
        assert_eq!((center.x, center.y), (0., 0.));
        let near = row.looking_at(-4., 4., 36.);
        let corner = row.looking_at(-18., 18., 36.);
        assert!(corner.x < near.x && near.x < 0.);
        assert_eq!(corner.y, -corner.x);
        assert!(corner.x.hypot(corner.y) <= 1.00001);
    }
}

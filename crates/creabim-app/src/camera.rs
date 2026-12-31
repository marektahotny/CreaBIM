use glam::{Mat4, Quat, Vec2, Vec3};

/// Orbit camera around a target point, Z up.
#[derive(Clone, Debug)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y: f32,
    /// Orthographic (parallel) projection instead of perspective. The
    /// visible height is the one perspective has at the target.
    pub ortho: bool,
}

/// The standard directions to look from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Top,
    /// From straight below, north up.
    Bottom,
    Front,
    Right,
    Back,
    Left,
    /// The default three-quarter view from the south-west.
    Iso,
}

impl Look {
    pub const ALL: [Look; 7] = [
        Look::Top,
        Look::Bottom,
        Look::Front,
        Look::Right,
        Look::Back,
        Look::Left,
        Look::Iso,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Look::Top => "Top",
            Look::Bottom => "Bottom",
            Look::Front => "Front",
            Look::Right => "Right",
            Look::Back => "Back",
            Look::Left => "Left",
            Look::Iso => "Iso",
        }
    }

    /// Yaw and pitch of the eye round the target. Front looks north, from
    /// the south.
    fn angles(self) -> (f32, f32) {
        use std::f32::consts::FRAC_PI_2;
        match self {
            // straight down and straight up, exactly: a pitch short of
            // 90° shows vertical edges as short diagonals
            Look::Top => (-FRAC_PI_2, FRAC_PI_2),
            Look::Bottom => (FRAC_PI_2, -FRAC_PI_2),
            Look::Front => (-FRAC_PI_2, 0.0),
            Look::Right => (0.0, 0.0),
            Look::Back => (FRAC_PI_2, 0.0),
            Look::Left => (std::f32::consts::PI, 0.0),
            Look::Iso => (-2.2, 0.55),
        }
    }
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::new(5.0, 3.0, 2.0),
            yaw: -2.2,
            pitch: 0.55,
            distance: 24.0,
            fov_y: 45f32.to_radians(),
            ortho: false,
        }
    }
}

/// Orbiting stops at straight down and straight up.
/// The closest the eye comes to its target, m: near enough to read a
/// fitting.
const MIN_DISTANCE: f32 = 0.03;

/// Zooming in closer than this, m, the eye walks on instead (a dolly): the
/// target goes ahead of it by as much, so zooming and panning keep an even
/// pace near the model instead of crawling to a stop (George 2026-11-22:
/// "spomaľuje / zrýchľuje posúvanie po scéne").
const DOLLY_BELOW: f32 = 2.0;
const PITCH_MAX: f32 = std::f32::consts::FRAC_PI_2;

/// Within this of an axis view (top, bottom, or level and square to an
/// axis) the camera shows the axis view exactly.
const AXIS_SNAP: f32 = 2.0 * std::f32::consts::PI / 180.0;

/// `a` snapped to the nearest multiple of `step` when it lies within
/// [`AXIS_SNAP`] of it.
fn snap_angle(a: f32, step: f32) -> f32 {
    let n = (a / step).round() * step;
    if (a - n).abs() < AXIS_SNAP {
        n
    } else {
        a
    }
}

impl OrbitCamera {
    /// The yaw and pitch the camera shows: the stored ones, snapped to the
    /// nearest axis view within about 2°. The stored angles stay as they
    /// are, so orbiting on moves off the axis view again.
    pub fn view_angles(&self) -> (f32, f32) {
        use std::f32::consts::FRAC_PI_2;
        let pitch = snap_angle(self.pitch, FRAC_PI_2).clamp(-FRAC_PI_2, FRAC_PI_2);
        let yaw = if pitch.abs() < AXIS_SNAP || pitch.abs() > FRAC_PI_2 - AXIS_SNAP {
            snap_angle(self.yaw, FRAC_PI_2)
        } else {
            self.yaw
        };
        (yaw, pitch)
    }

    pub fn eye(&self) -> Vec3 {
        let (yaw, pitch) = self.view_angles();
        let (sp, cp) = pitch.sin_cos();
        let (sy, cy) = yaw.sin_cos();
        self.target + Vec3::new(cp * cy, cp * sy, sp) * self.distance
    }

    /// The camera's up direction. Z, except straight down or up, where Z
    /// lies along the view: there the screen's up is the horizontal way
    /// the camera faces, so Top shows north (+Y) up.
    pub fn up(&self) -> Vec3 {
        let (yaw, pitch) = self.view_angles();
        let (sp, cp) = pitch.sin_cos();
        if cp > 1e-3 {
            return Vec3::Z;
        }
        let (sy, cy) = yaw.sin_cos();
        Vec3::new(-cy * sp.signum(), -sy * sp.signum(), 0.0)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye(), self.target, self.up());
        let aspect = aspect.max(0.01);
        let proj = if self.ortho {
            let h = self.half_height();
            // the near plane sits well behind the eye so nothing is clipped
            Mat4::orthographic_rh(-h * aspect, h * aspect, -h, h, -2000.0, 4000.0)
        } else {
            // the near plane comes in with the eye, so a close look at a
            // pipe or a fitting is not cut away
            Mat4::perspective_rh(
                self.fov_y,
                aspect,
                (self.distance * 0.05).clamp(0.002, 0.05),
                2000.0,
            )
        };
        proj * view
    }

    /// World-space ray through a point given in normalised device coordinates.
    pub fn ray(&self, ndc: Vec2, aspect: f32) -> (Vec3, Vec3) {
        let inv = self.view_proj(aspect).inverse();
        let near = inv.project_point3(ndc.extend(0.0));
        let far = inv.project_point3(ndc.extend(1.0));
        (near, (far - near).normalize())
    }

    /// Half the height seen at the target's distance.
    fn half_height(&self) -> f32 {
        self.distance * (self.fov_y / 2.0).tan()
    }

    /// Look from a standard direction, keeping the target and distance.
    pub fn look(&mut self, look: Look) {
        (self.yaw, self.pitch) = look.angles();
    }

    /// Orbit about `pivot` instead of the target, as Blender's "orbit
    /// around selection": the whole camera swings round the pivot, so the
    /// pivot stays where it is on screen.
    pub fn orbit_around(&mut self, pivot: Vec3, delta: Vec2) {
        let dyaw = -delta.x * 0.008;
        let pitch = (self.pitch + delta.y * 0.008).clamp(-PITCH_MAX, PITCH_MAX);
        let (sy, cy) = self.yaw.sin_cos();
        // the horizontal axis square to the view, defined at the poles too
        let axis = Vec3::new(sy, -cy, 0.0);
        let turn = Quat::from_rotation_z(dyaw) * Quat::from_axis_angle(axis, pitch - self.pitch);
        self.target = pivot + turn * (self.target - pivot);
        self.yaw += dyaw;
        self.pitch = pitch;
    }

    pub fn orbit(&mut self, delta: Vec2) {
        self.yaw -= delta.x * 0.008;
        self.pitch = (self.pitch + delta.y * 0.008).clamp(-PITCH_MAX, PITCH_MAX);
    }

    pub fn pan(&mut self, delta: Vec2, viewport_height: f32) {
        let eye = self.eye();
        let fwd = (self.target - eye).normalize();
        let right = fwd.cross(self.up()).normalize_or_zero();
        let up = right.cross(fwd);
        let k = 2.0 * self.distance * (self.fov_y / 2.0).tan() / viewport_height.max(1.0);
        self.target += (-right * delta.x + up * delta.y) * k;
    }

    pub fn zoom(&mut self, steps: f32) {
        let fwd = (self.target - self.eye()).normalize_or_zero();
        self.zoom_along(steps, fwd);
    }

    /// Zoom by `steps`; in perspective, near the model, the eye walks on
    /// along `way` (a unit vector) by an even step instead.
    fn zoom_along(&mut self, steps: f32, way: Vec3) {
        let want = self.distance * (1.0 - steps * 0.1).clamp(0.5, 1.5);
        if self.ortho || steps <= 0.0 || want >= DOLLY_BELOW || way == Vec3::ZERO {
            self.distance = want.clamp(MIN_DISTANCE, 1500.0);
            return;
        }
        // as far as the zoom would come down to the dolly's distance, the
        // rest walked on at the pace it has there
        let keep = self.distance.min(DOLLY_BELOW);
        let walk =
            (DOLLY_BELOW * (steps * 0.1).min(0.5) - (self.distance - keep).max(0.0)).max(0.0);
        let eye = self.eye();
        self.distance = keep;
        let fwd = (self.target - eye).normalize_or_zero();
        let eye = eye + way * walk;
        self.target = eye + fwd * keep;
        // walking in a direction other than straight ahead takes the
        // target along with the eye, so the view keeps its turn
    }

    /// Zoom toward the point under the pointer (`ndc`, in normalised
    /// device coordinates), as plans do: the target slides toward where
    /// the pointer ray meets the plane through the target, so that point
    /// stays under the pointer.
    pub fn zoom_at(&mut self, steps: f32, ndc: Vec2, aspect: f32) {
        let before = self.distance;
        let (origin, dir) = self.ray(ndc, aspect);
        let fwd = (self.target - self.eye()).normalize_or_zero();
        let target = self.target;
        self.zoom_along(steps, dir);
        if self.target != target {
            // walked on toward the pointer
            return;
        }
        let along = dir.dot(fwd);
        if along.abs() < 1e-4 {
            return;
        }
        let at = origin + dir * ((self.target - origin).dot(fwd) / along);
        self.target = at + (self.target - at) * (self.distance / before);
    }

    /// Zoom about `pivot` (the middle of what is selected): the target
    /// slides toward it as the eye comes in, so the pivot keeps its place
    /// on screen and ends up in the middle of the view's turning.
    pub fn zoom_about(&mut self, steps: f32, pivot: Vec3) {
        let before = self.distance;
        // toward the selection it comes right up close, as it always did
        self.zoom_along(steps, Vec3::ZERO);
        self.target = pivot + (self.target - pivot) * (self.distance / before);
    }

    /// Put the target at the depth of `p`, the eye and the way it looks
    /// left as they are, so a perspective view shows the same picture but
    /// zooms and orbits by how far `p` is. Orthographic views size the
    /// picture by the distance, so they stay as they are.
    pub fn rest_on(&mut self, p: Vec3) {
        if self.ortho {
            return;
        }
        let eye = self.eye();
        let fwd = (self.target - eye).normalize_or_zero();
        let depth = (p - eye).dot(fwd);
        if fwd == Vec3::ZERO || !depth.is_finite() || depth < MIN_DISTANCE {
            return;
        }
        self.target = eye + fwd * depth;
        self.distance = depth;
    }

    /// Fit a bounding box in view, for a viewport of the given aspect ratio.
    pub fn frame(&mut self, lo: Vec3, hi: Vec3, aspect: f32) {
        self.target = (lo + hi) / 2.0;
        let radius = (hi - lo).length().max(1.0) / 2.0;
        let half_fov_x = ((self.fov_y / 2.0).tan() * aspect.max(0.1)).atan();
        let half_fov = half_fov_x.min(self.fov_y / 2.0);
        self.distance = radius / half_fov.sin() * 1.05;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_about_a_pivot_keeps_it_on_screen_and_comes_close() {
        let mut c = OrbitCamera::default();
        let pivot = Vec3::new(3.0, 2.0, 0.4);
        let at = |c: &OrbitCamera| c.view_proj(1.5).project_point3(pivot).truncate();
        let before = at(&c);
        for _ in 0..200 {
            c.zoom_about(2.0, pivot);
        }
        assert!((at(&c) - before).length() < 1e-3);
        // as close as a fitting needs, the pivot still in front of the eye
        assert!(c.distance <= 0.031);
        assert!((c.eye() - pivot).length() < 1.0);
    }

    #[test]
    fn orbiting_round_a_pivot_keeps_it_on_screen() {
        let mut c = OrbitCamera::default();
        let pivot = Vec3::new(8.0, 1.0, 0.5);
        let at = |c: &OrbitCamera| c.view_proj(1.5).project_point3(pivot);
        let before = at(&c);
        c.orbit_around(pivot, Vec2::new(40.0, -25.0));
        let after = at(&c);
        assert!(
            (before - after).truncate().length() < 1e-3,
            "{before} {after}"
        );
        assert!((c.pitch - (0.55 - 0.2)).abs() < 1e-5);
    }

    #[test]
    fn the_top_view_looks_straight_down_with_north_up() {
        for ortho in [false, true] {
            let mut c = OrbitCamera {
                ortho,
                target: Vec3::ZERO,
                ..Default::default()
            };
            c.look(Look::Top);
            let vp = c.view_proj(1.5);
            // a vertical edge under the target is a point
            let foot = vp.project_point3(Vec3::ZERO);
            let head = vp.project_point3(Vec3::new(0.0, 0.0, 3.0));
            assert!((foot - head).truncate().length() < 1e-5, "{foot} {head}");
            // north (+Y) is up the screen, east (+X) to the right
            assert!(vp.project_point3(Vec3::Y).y > 0.1);
            assert!(vp.project_point3(Vec3::X).x > 0.05);
            c.look(Look::Bottom);
            let vp = c.view_proj(1.5);
            assert!(vp.project_point3(Vec3::Y).y > 0.1);
            let head = vp.project_point3(Vec3::new(0.0, 0.0, -3.0));
            assert!((vp.project_point3(Vec3::ZERO) - head).truncate().length() < 1e-5);
        }
    }

    #[test]
    fn orbiting_near_an_axis_view_snaps_to_it_and_on_past_it() {
        let mut c = OrbitCamera::default();
        c.look(Look::Front);
        // 1° off level and square: shown exactly level and square
        c.pitch = 1f32.to_radians();
        c.yaw += 1f32.to_radians();
        let (yaw, pitch) = c.view_angles();
        assert_eq!(pitch, 0.0);
        assert!((yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // further off, it follows the orbit
        c.pitch = 5f32.to_radians();
        assert_eq!(c.view_angles().1, c.pitch);
        // orbiting up stops at straight down, and pans still work there
        c.orbit(Vec2::new(0.0, 1000.0));
        assert_eq!(c.view_angles().1, std::f32::consts::FRAC_PI_2);
        let before = c.target;
        c.pan(Vec2::new(10.0, 0.0), 600.0);
        assert!((c.target - before).length() > 1e-4);
        assert!((c.target - before).z.abs() < 1e-6);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        for ortho in [false, true] {
            let mut c = OrbitCamera {
                ortho,
                ..Default::default()
            };
            let ndc = Vec2::new(0.6, -0.4);
            let (o, d) = c.ray(ndc, 1.5);
            let fwd = (c.target - c.eye()).normalize();
            let p = o + d * ((c.target - o).dot(fwd) / d.dot(fwd));
            c.zoom_at(3.0, ndc, 1.5);
            assert!(c.distance < 24.0, "it zoomed in");
            let after = c.view_proj(1.5).project_point3(p).truncate();
            assert!((after - ndc).length() < 1e-3, "{ortho}: {after}");
        }
    }

    #[test]
    fn orthographic_rays_are_parallel() {
        let c = OrbitCamera {
            ortho: true,
            ..Default::default()
        };
        let (_, a) = c.ray(Vec2::new(-0.8, 0.3), 1.5);
        let (_, b) = c.ray(Vec2::new(0.7, -0.6), 1.5);
        assert!(a.dot(b) > 0.9999);
    }

    /// Zooming in near the model walks the eye on at an even pace: it does
    /// not crawl to a stop, and panning there keeps its speed.
    #[test]
    fn zooming_in_close_walks_on_at_an_even_pace() {
        let mut c = OrbitCamera {
            distance: 3.0,
            ..Default::default()
        };
        let mut steps = vec![];
        for _ in 0..12 {
            let before = c.eye();
            c.zoom_at(1.0, Vec2::ZERO, 1.5);
            steps.push(c.eye().distance(before));
        }
        // once in close every step is the same and none is tiny
        let last = &steps[4..];
        assert!(
            last.iter().all(|s| (s - last[0]).abs() < 1e-4 && *s > 0.1),
            "{steps:?}"
        );
        assert!(c.distance >= DOLLY_BELOW - 1e-6, "{}", c.distance);
        // zooming out comes back the usual way
        let d = c.distance;
        c.zoom(-1.0);
        assert!(c.distance > d);
    }

    #[test]
    fn resting_on_a_point_keeps_the_picture() {
        let mut cam = OrbitCamera::default();
        let before = cam.view_proj(1.5);
        let p = cam.eye() + (cam.target - cam.eye()).normalize() * 7.0 + Vec3::new(0.5, -0.3, 0.2);
        cam.rest_on(p);
        let after = cam.view_proj(1.5);
        // the same eye looking the same way: points land where they did
        for q in [Vec3::new(1.0, 2.0, 0.0), Vec3::new(-3.0, 4.0, 2.5), p] {
            let (a, b) = (before.project_point3(q), after.project_point3(q));
            assert!((a.truncate() - b.truncate()).length() < 1e-3, "{a} {b}");
        }
        assert!(
            (cam.distance - (p - cam.eye()).dot((cam.target - cam.eye()).normalize())).abs() < 1e-3
        );
    }

    #[test]
    fn orbiting_round_a_surface_point_keeps_it_on_screen() {
        let mut cam = OrbitCamera::default();
        let p = Vec3::new(2.0, 1.0, 0.5);
        let at = |c: &OrbitCamera| c.view_proj(1.5).project_point3(p).truncate();
        let was = at(&cam);
        cam.orbit_around(p, Vec2::new(40.0, 15.0));
        assert!((at(&cam) - was).length() < 1e-3);
    }
}

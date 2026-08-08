//! Stick deadzone + N-way sector bucketing, shared by both sticks. Pure
//! math, no gilrs dependency, fully unit-testable.
//!
//! This function's own contract: it expects up = negative y, down =
//! positive y, right = positive x, left = negative x — matching the *raw
//! evdev* convention confirmed against the user's DualSense (see README).
//!
//! `gilrs` does not pass that through unchanged, though: confirmed live via
//! `--debug` against the real pad, gilrs normalizes to +Y=up itself (the
//! opposite sign), so `config.rs`'s `invert_*_stick_y` defaults are `true`
//! to correct for it before values ever reach this module. `invert_y`
//! stays as a config-level escape hatch regardless, in case a future gilrs
//! version or an unusual gamepad backend behaves differently.

use crate::action::{Direction, FaceButton};

/// Shared core: buckets (x, y) into one of `n_sectors` equal wedges centered
/// on the cardinal/ordinal angles, or `None` if within the deadzone.
pub fn bucket_sector(x: f32, y: f32, deadzone: f32, n_sectors: usize, invert_y: bool) -> Option<usize> {
    let y = if invert_y { -y } else { y };
    let magnitude = (x * x + y * y).sqrt();

    if magnitude < deadzone {
        return None;
    }

    // Compass bearing clockwise from north, where north = (x=0, y=-1) in
    // our confirmed convention: bearing = atan2(east-component, north-
    // component) = atan2(x, -y). (Note the argument order: Rust's
    // `a.atan2(b)` returns the angle of point (b, a), i.e. atan2(y=a, x=b)
    // in the usual convention — getting this backwards silently produces a
    // 90-degree-rotated result, which is exactly what the test suite below
    // is here to catch.)
    let angle = x.atan2(-y);
    let mut degrees = angle.to_degrees();
    if degrees < 0.0 {
        degrees += 360.0;
    }

    let sector_width = 360.0 / n_sectors as f32;
    let sector = ((degrees + sector_width / 2.0) / sector_width).floor() as i64;
    let sector = sector.rem_euclid(n_sectors as i64);

    Some(sector as usize)
}

/// Left stick: 8-way compass direction for group selection.
pub fn bucket_direction(x: f32, y: f32, deadzone: f32, invert_y: bool) -> Option<Direction> {
    bucket_sector(x, y, deadzone, 8, invert_y).map(|s| Direction::RING[s])
}

/// Right stick: 4-way quadrant for the alternate face-button-equivalent
/// selector. Sector order matches Direction::RING's compass bearings
/// (0=up, 1=right, 2=down, 3=left) so the mapping table reads naturally.
pub fn bucket_quadrant(
    x: f32,
    y: f32,
    deadzone: f32,
    invert_y: bool,
    map: &QuadrantMap,
) -> Option<FaceButton> {
    let sector = bucket_sector(x, y, deadzone, 4, invert_y)?;
    Some(match sector {
        0 => map.up,
        1 => map.right,
        2 => map.down,
        3 => map.left,
        _ => unreachable!("4-sector bucket only produces 0..=3"),
    })
}

#[derive(Clone, Copy, Debug)]
pub struct QuadrantMap {
    pub up: FaceButton,
    pub right: FaceButton,
    pub down: FaceButton,
    pub left: FaceButton,
}

impl Default for QuadrantMap {
    /// Mirrors the physical A/B/X/Y diamond: Up=Y, Right=B, Down=A, Left=X.
    fn default() -> Self {
        QuadrantMap {
            up: FaceButton::Y,
            right: FaceButton::B,
            down: FaceButton::A,
            left: FaceButton::X,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DZ: f32 = 0.25;

    #[test]
    fn center_within_deadzone_is_none() {
        assert_eq!(bucket_direction(0.0, 0.0, DZ, false), None);
        assert_eq!(bucket_direction(0.1, 0.1, DZ, false), None);
    }

    #[test]
    fn eight_sector_centers_resolve_correctly() {
        // (x, y) in our confirmed convention: up = -y, right = +x.
        assert_eq!(bucket_direction(0.0, -1.0, DZ, false), Some(Direction::N));
        assert_eq!(bucket_direction(1.0, -1.0, DZ, false), Some(Direction::NE));
        assert_eq!(bucket_direction(1.0, 0.0, DZ, false), Some(Direction::E));
        assert_eq!(bucket_direction(1.0, 1.0, DZ, false), Some(Direction::SE));
        assert_eq!(bucket_direction(0.0, 1.0, DZ, false), Some(Direction::S));
        assert_eq!(bucket_direction(-1.0, 1.0, DZ, false), Some(Direction::SW));
        assert_eq!(bucket_direction(-1.0, 0.0, DZ, false), Some(Direction::W));
        assert_eq!(bucket_direction(-1.0, -1.0, DZ, false), Some(Direction::NW));
    }

    #[test]
    fn eight_sector_boundaries_lean_toward_nearest_center() {
        // Just past the N/NE boundary (22.5 deg) should still read N.
        let angle = 20f32.to_radians();
        let (x, y) = (angle.sin(), -angle.cos());
        assert_eq!(bucket_direction(x, y, DZ, false), Some(Direction::N));

        // Just past 22.5 deg should flip to NE.
        let angle = 25f32.to_radians();
        let (x, y) = (angle.sin(), -angle.cos());
        assert_eq!(bucket_direction(x, y, DZ, false), Some(Direction::NE));
    }

    #[test]
    fn invert_y_flips_up_down() {
        assert_eq!(bucket_direction(0.0, -1.0, DZ, true), Some(Direction::S));
        assert_eq!(bucket_direction(0.0, 1.0, DZ, true), Some(Direction::N));
    }

    #[test]
    fn four_sector_quadrants_map_to_diamond_face_buttons() {
        let map = QuadrantMap::default();
        assert_eq!(bucket_quadrant(0.0, -1.0, DZ, false, &map), Some(FaceButton::Y)); // up
        assert_eq!(bucket_quadrant(1.0, 0.0, DZ, false, &map), Some(FaceButton::B)); // right
        assert_eq!(bucket_quadrant(0.0, 1.0, DZ, false, &map), Some(FaceButton::A)); // down
        assert_eq!(bucket_quadrant(-1.0, 0.0, DZ, false, &map), Some(FaceButton::X)); // left
    }

    #[test]
    fn four_sector_center_within_deadzone_is_none() {
        let map = QuadrantMap::default();
        assert_eq!(bucket_quadrant(0.05, 0.05, DZ, false, &map), None);
    }
}

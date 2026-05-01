use glam::{Affine2, Mat3, Vec2};


/// Local TRS transform used by rigs and animation poses.
///
/// Convert to [`Affine2`] for chaining with physics offsets and hierarchy solves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform2 {
    pub translation: Vec2,
    pub rotation: f32,
    pub scale: Vec2,
}

impl Transform2 {
    pub const IDENTITY: Self = Self {
        translation: Vec2::ZERO,
        rotation: 0.0,
        scale: Vec2::ONE,
    };

    pub fn new(translation: Vec2, rotation: f32, scale: Vec2) -> Self {
        return Self {
            translation,
            rotation,
            scale,
        };
    }

    pub fn to_affine(&self) -> Affine2 {
        return Affine2::from_scale_angle_translation(self.scale, self.rotation, self.translation);
    }

    pub fn to_mat3(&self) -> Mat3 {
        let m = self.to_affine();
        return Mat3::from_cols(
            m.matrix2.x_axis.extend(0.0),
            m.matrix2.y_axis.extend(0.0),
            m.translation.extend(1.0),
        );
    }

    pub fn lerp(a: Self, b: Self, t: f32) -> Self {
        return Self {
            translation: a.translation.lerp(b.translation, t),
            scale: a.scale.lerp(b.scale, t),
            rotation: lerp_angle_rad(a.rotation, b.rotation, t),
        };
    }

    pub fn from_affine(m: Affine2) -> Self {
        let (scale, rotation, translation) = m.to_scale_angle_translation();
        return Self {
            translation,
            rotation,
            scale,
        };
    }
}

fn lerp_angle_rad(from: f32, to: f32, t: f32) -> f32 {
    let two_pi = std::f32::consts::TAU;
    let mut delta = to - from;
    delta = (delta + std::f32::consts::PI).rem_euclid(two_pi) - std::f32::consts::PI;
    return from + delta * t;
}

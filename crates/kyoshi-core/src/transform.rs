use glam::{Affine2, Mat3, Vec2};

/// Local TRS transform used by rigs and animation poses.
///
/// Convert to [`Affine2`] for chaining with physics offsets and hierarchy solves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform2 {
    /// Position of this node in its parent's space (same units as the viewport / rig space).
    pub translation: Vec2,
    /// Rotation in radians about the Z axis (positive angles follow the usual 2D CCW convention).
    pub rotation: f32,
    /// Non-uniform scale along local X and Y before rotation is applied (see [`Affine2::from_scale_angle_translation`] order in [`Self::to_affine`]).
    pub scale: Vec2,
}

impl Transform2 {
    pub const IDENTITY: Self = Self {
        translation: Vec2::ZERO,
        rotation: 0.0,
        scale: Vec2::ONE,
    };

    /// Builds a transform from translation (pixels/units), rotation (radians), and per-axis scale.
    pub fn new(translation: Vec2, rotation: f32, scale: Vec2) -> Self {
        return Self {
            translation,
            rotation,
            scale,
        };
    }

    /// Converts this TRS into glam's 2D affine matrix (matches [`Affine2::from_scale_angle_translation`]).
    pub fn to_affine(&self) -> Affine2 {
        return Affine2::from_scale_angle_translation(self.scale, self.rotation, self.translation);
    }

    /// Homogeneous 3×3 matrix for GPU paths; same convention as [`Self::to_affine`].
    pub fn to_mat3(&self) -> Mat3 {
        let local_affine = self.to_affine();
        return Mat3::from_cols(
            local_affine.matrix2.x_axis.extend(0.0),
            local_affine.matrix2.y_axis.extend(0.0),
            local_affine.translation.extend(1.0),
        );
    }

    /// Linear blend of translation/scale and shortest-arc rotation (radians).
    pub fn lerp(from_transform: Self, to_transform: Self, blend_factor: f32) -> Self {
        return Self {
            translation: from_transform
                .translation
                .lerp(to_transform.translation, blend_factor),
            scale: from_transform.scale.lerp(to_transform.scale, blend_factor),
            rotation: lerp_angle_rad(
                from_transform.rotation,
                to_transform.rotation,
                blend_factor,
            ),
        };
    }

    /// Recovers TRS from an affine matrix (expects no shear; scale sign follows determinant).
    pub fn from_affine(local_affine: Affine2) -> Self {
        let (scale, rotation, translation) = local_affine.to_scale_angle_translation();
        return Self {
            translation,
            rotation,
            scale,
        };
    }
}

/// Interpolates angles in radians along the shortest arc into `[-pi, pi]`.
fn lerp_angle_rad(from_radians: f32, to_radians: f32, blend_factor: f32) -> f32 {
    let full_turn = std::f32::consts::TAU;
    let mut delta = to_radians - from_radians;
    delta = (delta + std::f32::consts::PI).rem_euclid(full_turn) - std::f32::consts::PI;
    return from_radians + delta * blend_factor;
}

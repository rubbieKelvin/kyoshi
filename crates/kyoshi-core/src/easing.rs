#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    Smoothstep,
}

/// Maps a scalar in roughly `[0, 1]` through the easing curve (input is clamped).
pub fn apply(curve: Easing, unit_interval: f32) -> f32 {
    let clamped = unit_interval.clamp(0.0, 1.0);
    return match curve {
        Easing::Linear => clamped,
        Easing::Smoothstep => smoothstep(clamped),
    };
}

/// Standard smooth Hermite step on `[0, 1]`.
fn smoothstep(unit_interval: f32) -> f32 {
    return unit_interval * unit_interval * (3.0 - 2.0 * unit_interval);
}

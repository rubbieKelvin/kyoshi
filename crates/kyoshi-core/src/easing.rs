#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    Smoothstep,
}

/// Maps `t_clamped ∈ [0,1]` through the easing curve (also clamps input).
pub fn apply(easing: Easing, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    return match easing {
        Easing::Linear => t,
        Easing::Smoothstep => smoothstep(t),
    };
}

fn smoothstep(t: f32) -> f32 {
    return t * t * (3.0 - 2.0 * t);
}

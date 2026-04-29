//! Push [`RigDocument`] layer descriptions into the live ECS pose (transform, anchor, rest, role).

use avatar_core::rig::LayerRole;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::rig_components::{EyeBlink, RigLayer, RigLayerRole, RigRestTransform};
use super::rig_document::{RigDocument, RigEntityIndex};

fn blink_seed(id: &str) -> u32 {
    return id
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
}

/// Converts rig pivot `(0–1)` with top-left origin into Bevy’s [`Anchor`] (normalized from sprite center).
pub fn rig_pivot_to_anchor(px: f32, py: f32) -> Anchor {
    return Anchor::from(Vec2::new(px - 0.5, 0.5 - py));
}

/// Applies every layer in `document` to matching entities. Preserves each entity’s draw-order `translation.z`.
///
/// Runs before idle systems so breathing/blink still apply on top of this rest pose.
pub fn sync_rig_document_to_ecs(
    document: Res<RigDocument>,
    index: Res<RigEntityIndex>,
    mut q: Query<
        (
            &mut Transform,
            &mut RigRestTransform,
            &mut Anchor,
            &mut RigLayerRole,
            Has<EyeBlink>,
        ),
        With<RigLayer>,
    >,
    mut commands: Commands,
) {
    if index.0.is_empty() {
        return;
    }

    for desc in &document.model.layers {
        let Some(&entity) = index.0.get(&desc.id.0) else {
            continue;
        };

        let Ok((mut tr, mut rest, mut anchor, mut role, has_blink)) = q.get_mut(entity) else {
            continue;
        };

        let keep_z = tr.translation.z;
        let new_tr = Transform {
            translation: Vec3::new(desc.translation[0], desc.translation[1], keep_z),
            rotation: Quat::from_rotation_z(desc.rotation),
            scale: Vec3::new(desc.scale[0], desc.scale[1], 1.0),
        };
        *tr = new_tr;
        *rest = RigRestTransform(new_tr);
        *anchor = rig_pivot_to_anchor(desc.pivot[0], desc.pivot[1]);
        role.0 = desc.role;

        if desc.role == LayerRole::Eyes && !has_blink {
            commands.entity(entity).insert(EyeBlink::new_seeded(
                blink_seed(&desc.id.0) ^ 0x9E37_79B9u32,
            ));
        }

        if desc.role != LayerRole::Eyes && has_blink {
            commands.entity(entity).remove::<EyeBlink>();
        }
    }
}

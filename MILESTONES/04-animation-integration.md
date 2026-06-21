# Milestone 4: Animation State Machine Integration

**Status:** ✅ Complete

## Goal

Wire the (already implemented and tested) `AnimationStateMachine` into `AvatarDocument`, define idle and speaking animation states in the sample rig, and make `compute_world_transforms` use animated poses instead of raw `bind_rest`.

## Why fourth

The animation state machine runtime exists in `kyoshi-core` and is fully tested — it just needs to be instantiated and wired into the rendering pipeline to enable state-driven poses. This is also a prerequisite for audio reactivity (Milestone 6).

## Files to modify

- `crates/kyoshi-core/src/animation.rs` — add `set_steady_state` method for instant cuts (snap to state without blending)
- `crates/kyoshi-core/tests/rig_animation.rs` — add tests for instant cuts and state persistence
- `crates/kyoshi/src/sample.rs` — extend `create_sample_rig` to also return animation state definitions
- `crates/kyoshi/src/ui/avatar_document.rs` — add `AnimationStateMachine` field, modify `compute_world_transforms`, add animation tick
- `crates/kyoshi/src/ui/bottom_panel.rs` — add "Animation" tab with state trigger buttons
- `crates/kyoshi/src/ui/mod.rs` — add pre-read animation state info struct
- `crates/kyoshi/src/main.rs` — wire animation setup + tick

## Key implementation decisions

- **State definitions for sample rig**: "idle" = all nodes at bind_rest (identity deltas). "speaking" = mouth node translated down ~20px, eyes scale_y reduced to ~0.3 (squint). These are stored as `HashMap<StateId, Vec<Transform2>>` where each pose is a dense vector of absolute locals per node index.
- **Pipeline update**: `compute_world_transforms` changes from reading `bind_rest` directly → calling `animation_machine.sample_locals()`. New pipeline: sample animation → apply physics offsets → solve hierarchy.
- **Animation tick**: Add alongside physics tick. Use real wall-clock delta time (not fixed 1/60s). Derive from `Instant::now()` elapsed since last frame.
- **Bottom panel "Animation" tab**: Shows current state name, optional transition progress bar, and trigger buttons (Idle / Speaking). Buttons dispatch `document.update(cx, |doc, doc_cx| doc.play_transition("speaking", doc_cx))`.
- **`set_steady_state`**: Useful for instant cuts (no blend). Snaps `current` to the given state and clears any in-flight transition.

## Verification

- [x] Launch app: avatar shows in "idle" pose with hair physics swaying
- [x] Click "Speaking" button → mouth opens (translates down), eyes squint, smooth transition over ~0.3s
- [x] During transition: blend visible in viewport (mouth moves gradually)
- [x] Click "Idle" button → mouth closes, eyes normalize, smooth transition back
- [x] Hair physics continues to sway during and after transitions
- [x] `cargo test -p kyoshi-core` passes (10/10)

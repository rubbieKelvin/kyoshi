use std::collections::HashMap;

use crate::easing::{apply as apply_easing, Easing};
use crate::transform::Transform2;

pub type StateId = String;

/// In-flight blend between two named animation states.
#[derive(Clone, Debug)]
pub struct Transition {
    /// Pose key in [`AnimationStateMachine::states`] when the blend began (typically the old steady state).
    pub from: StateId,
    /// Pose set being blended toward when the transition completes.
    pub to: StateId,
    /// Total blend duration in seconds (`elapsed_secs` runs from `0` up to this value).
    pub duration_secs: f32,
    /// Time spent in this transition so far, in seconds; used to compute the easing input.
    pub elapsed_secs: f32,
    /// Easing curve applied to the linear `elapsed / duration` ratio before per-node lerp.
    pub easing: Easing,
}

/// Dense absolute local poses per logical state, plus optional timed transitions.
#[derive(Clone, Debug)]
pub struct AnimationStateMachine {
    /// Length of every pose vector in [`Self::states`] (matches rig [`crate::rig::Rig::node_count`]).
    node_count: usize,
    /// Named animation states; each value is a dense `Vec` of absolute locals, one per node index.
    pub states: HashMap<StateId, Vec<Transform2>>,
    /// Steady pose when no transition is playing (also the starting point for the next blend).
    current: StateId,
    /// When `Some`, [`Self::sample_locals`] lerps between `from` and `to`.
    transition: Option<Transition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimationStateMachineError {
    /// Requested state key missing from [`AnimationStateMachine::states`].
    UnknownState(
        /// State id that was not present in the machine's map.
        StateId,
    ),
    WrongPoseLength {
        /// Which state's pose vector had the wrong length.
        state: StateId,
        /// Required length (`node_count`).
        expected: usize,
        /// Observed pose length in the map.
        actual: usize,
    },
    /// [`AnimationStateMachine::begin_transition`] was called with `duration_secs <= 0`.
    ZeroOrNegativeTransitionDuration,
}

impl AnimationStateMachine {
    /// Builds a machine; every pose vector must have length `node_count` and `initial` must exist.
    pub fn try_new(
        node_count: usize,
        initial_state_id: StateId,
        poses_by_state: HashMap<StateId, Vec<Transform2>>,
    ) -> Result<Self, AnimationStateMachineError> {
        for (state_id, local_pose) in &poses_by_state {
            if local_pose.len() != node_count {
                return Err(AnimationStateMachineError::WrongPoseLength {
                    state: state_id.clone(),
                    expected: node_count,
                    actual: local_pose.len(),
                });
            }
        }

        let machine = Self {
            node_count,
            states: poses_by_state,
            current: initial_state_id.clone(),
            transition: None,
        };

        machine.validate_state_pose(&initial_state_id)?;
        return Ok(machine);
    }

    fn validate_state_pose(&self, state_id: &StateId) -> Result<(), AnimationStateMachineError> {
        let local_pose = self
            .states
            .get(state_id)
            .ok_or_else(|| AnimationStateMachineError::UnknownState(state_id.clone()))?;
        if local_pose.len() != self.node_count {
            return Err(AnimationStateMachineError::WrongPoseLength {
                state: state_id.clone(),
                expected: self.node_count,
                actual: local_pose.len(),
            });
        }
        return Ok(());
    }

    pub fn current_state(&self) -> &StateId {
        return &self.current;
    }

    pub fn transition(&self) -> Option<&Transition> {
        return self.transition.as_ref();
    }

    /// Instantly snap to a state, clearing any in-flight transition.
    pub fn set_state(&mut self, state_id: StateId) -> Result<(), AnimationStateMachineError> {
        self.validate_state_pose(&state_id)?;
        self.current = state_id;
        self.transition = None;
        return Ok(());
    }

    /// Starts blending toward `target_state_id` over `duration_secs` using `easing`.
    pub fn begin_transition(
        &mut self,
        target_state_id: StateId,
        duration_secs: f32,
        easing: Easing,
    ) -> Result<(), AnimationStateMachineError> {
        if duration_secs <= 0.0 {
            return Err(AnimationStateMachineError::ZeroOrNegativeTransitionDuration);
        }
        self.validate_state_pose(&target_state_id)?;

        let source_state_id = self.current.clone();
        self.transition = Some(Transition {
            from: source_state_id,
            to: target_state_id,
            duration_secs,
            elapsed_secs: 0.0,
            easing,
        });
        return Ok(());
    }

    /// Advances transition time; call [`Self::sample_locals`] after to read the blended pose.
    pub fn step(&mut self, dt_secs: f32) {
        if let Some(transition) = &mut self.transition {
            transition.elapsed_secs += dt_secs;
            if transition.elapsed_secs >= transition.duration_secs {
                self.current = transition.to.clone();
                self.transition = None;
            }
        }
    }

    /// Current locals: either the steady state or an eased blend between transition endpoints.
    pub fn sample_locals(&self) -> Result<Vec<Transform2>, AnimationStateMachineError> {
        match &self.transition {
            None => self.locals_for_state(&self.current),
            Some(transition) => {
                let blend_linear = transition.elapsed_secs / transition.duration_secs;
                let blend_unit_interval = blend_linear.clamp(0.0, 1.0);
                let eased_blend = apply_easing(transition.easing, blend_unit_interval);
                let from_locals = self.locals_for_state(&transition.from)?;
                let to_locals = self.locals_for_state(&transition.to)?;
                let blended_local_transforms: Vec<Transform2> = from_locals
                    .iter()
                    .zip(to_locals.iter())
                    .map(|(from_transform, to_transform)| {
                        Transform2::lerp(*from_transform, *to_transform, eased_blend)
                    })
                    .collect();
                return Ok(blended_local_transforms);
            }
        }
    }

    fn locals_for_state(
        &self,
        state_id: &StateId,
    ) -> Result<Vec<Transform2>, AnimationStateMachineError> {
        let local_pose = self
            .states
            .get(state_id)
            .ok_or_else(|| AnimationStateMachineError::UnknownState(state_id.clone()))?;
        if local_pose.len() != self.node_count {
            return Err(AnimationStateMachineError::WrongPoseLength {
                state: state_id.clone(),
                expected: self.node_count,
                actual: local_pose.len(),
            });
        }
        return Ok(local_pose.clone());
    }
}

use std::collections::HashMap;

use crate::easing::{apply as apply_easing, Easing};
use crate::transform::Transform2;

pub type StateId = String;

#[derive(Clone, Debug)]
pub struct Transition {
    pub from: StateId,
    pub to: StateId,
    pub duration_secs: f32,
    pub elapsed_secs: f32,
    pub easing: Easing,
}

#[derive(Clone, Debug)]
pub struct AnimationStateMachine {
    node_count: usize,
    pub states: HashMap<StateId, Vec<Transform2>>,
    current: StateId,
    transition: Option<Transition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimationStateMachineError {
    UnknownState(StateId),
    WrongPoseLength {
        state: StateId,
        expected: usize,
        actual: usize,
    },
    ZeroOrNegativeTransitionDuration,
}

impl AnimationStateMachine {
    pub fn try_new(
        node_count: usize,
        initial_state: StateId,
        poses: HashMap<StateId, Vec<Transform2>>,
    ) -> Result<Self, AnimationStateMachineError> {
        for (id, pose) in &poses {
            if pose.len() != node_count {
                return Err(AnimationStateMachineError::WrongPoseLength {
                    state: id.clone(),
                    expected: node_count,
                    actual: pose.len(),
                });
            }
        }

        let machine = Self {
            node_count,
            states: poses,
            current: initial_state.clone(),
            transition: None,
        };

        machine.validate_state_pose(&initial_state)?;
        return Ok(machine);
    }

    fn validate_state_pose(&self, state: &StateId) -> Result<(), AnimationStateMachineError> {
        let pose = self
            .states
            .get(state)
            .ok_or_else(|| AnimationStateMachineError::UnknownState(state.clone()))?;
        if pose.len() != self.node_count {
            return Err(AnimationStateMachineError::WrongPoseLength {
                state: state.clone(),
                expected: self.node_count,
                actual: pose.len(),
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

    pub fn begin_transition(
        &mut self,
        to: StateId,
        duration_secs: f32,
        easing: Easing,
    ) -> Result<(), AnimationStateMachineError> {
        if duration_secs <= 0.0 {
            return Err(AnimationStateMachineError::ZeroOrNegativeTransitionDuration);
        }
        self.validate_state_pose(&to)?;

        let from = self.current.clone();
        self.transition = Some(Transition {
            from,
            to,
            duration_secs,
            elapsed_secs: 0.0,
            easing,
        });
        return Ok(());
    }

    pub fn step(&mut self, dt_secs: f32) {
        if let Some(trans) = &mut self.transition {
            trans.elapsed_secs += dt_secs;
            if trans.elapsed_secs >= trans.duration_secs {
                self.current = trans.to.clone();
                self.transition = None;
            }
        }
    }

    pub fn sample_locals(&self) -> Result<Vec<Transform2>, AnimationStateMachineError> {
        match &self.transition {
            None => self.locals_for_state(&self.current),
            Some(trans) => {
                let alpha_raw = trans.elapsed_secs / trans.duration_secs;
                let alpha_raw = alpha_raw.clamp(0.0, 1.0);
                let t = apply_easing(trans.easing, alpha_raw);
                let a = self.locals_for_state(&trans.from)?;
                let b = self.locals_for_state(&trans.to)?;
                let blended = a
                    .iter()
                    .zip(b.iter())
                    .map(|(x, y)| Transform2::lerp(*x, *y, t))
                    .collect();
                return Ok(blended);
            }
        }
    }

    fn locals_for_state(
        &self,
        state: &StateId,
    ) -> Result<Vec<Transform2>, AnimationStateMachineError> {
        let pose = self
            .states
            .get(state)
            .ok_or_else(|| AnimationStateMachineError::UnknownState(state.clone()))?;
        if pose.len() != self.node_count {
            return Err(AnimationStateMachineError::WrongPoseLength {
                state: state.clone(),
                expected: self.node_count,
                actual: pose.len(),
            });
        }
        return Ok(pose.clone());
    }
}

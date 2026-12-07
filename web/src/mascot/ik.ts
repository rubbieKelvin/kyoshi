import * as THREE from "three";

const pU = new THREE.Vector3();
const pL = new THREE.Vector3();
const pH = new THREE.Vector3();
const dir = new THREE.Vector3();
const want = new THREE.Vector3();
const axis = new THREE.Vector3();
const elbow = new THREE.Vector3();
const reach = new THREE.Vector3();
const qDelta = new THREE.Quaternion();
const qWorld = new THREE.Quaternion();
const qParent = new THREE.Quaternion();
const qSolved = new THREE.Quaternion();

export interface ArmChain {
  upper: THREE.Object3D;
  lower: THREE.Object3D;
  hand: THREE.Object3D;
}

/** Turns `bone` in world space so the direction `from` points along `to`, keeping its children attached. */
function aim(bone: THREE.Object3D, from: THREE.Vector3, to: THREE.Vector3): void {
  qDelta.setFromUnitVectors(from, to);
  bone.getWorldQuaternion(qWorld);
  qWorld.premultiply(qDelta);
  if (bone.parent) bone.parent.getWorldQuaternion(qParent);
  else qParent.identity();
  qSolved.copy(qParent).invert().multiply(qWorld);
  bone.quaternion.copy(qSolved);
  bone.updateMatrixWorld(true);
}

/**
 * Two-bone arm IK in world space. Moves the wrist to `target` (clamped to what the arm can reach),
 * bending the elbow toward `pole`. `weight` blends from the current pose to the solved one.
 * World matrices must be current when this is called.
 */
export function solveArm(arm: ArmChain, target: THREE.Vector3, pole: THREE.Vector3, weight: number): void {
  if (weight <= 0.001) return;
  const { upper, lower, hand } = arm;
  const startUpper = upper.quaternion.clone();
  const startLower = lower.quaternion.clone();

  upper.getWorldPosition(pU);
  lower.getWorldPosition(pL);
  hand.getWorldPosition(pH);
  const a = pU.distanceTo(pL);
  const b = pL.distanceTo(pH);
  if (a < 1e-4 || b < 1e-4) return;

  axis.subVectors(target, pU);
  const rawDist = axis.length();
  if (rawDist < 1e-4) return;
  axis.divideScalar(rawDist);
  const dist = THREE.MathUtils.clamp(rawDist, Math.abs(a - b) + 1e-3, a + b - 1e-3);

  const along = (a * a - b * b + dist * dist) / (2 * dist);
  const height = Math.sqrt(Math.max(a * a - along * along, 0));
  want.copy(pole).addScaledVector(axis, -pole.dot(axis));
  if (want.lengthSq() < 1e-6) want.set(0, -1, 0).addScaledVector(axis, axis.y);
  want.normalize();
  elbow.copy(pU).addScaledVector(axis, along).addScaledVector(want, height);

  dir.subVectors(pL, pU).normalize();
  want.subVectors(elbow, pU).normalize();
  aim(upper, dir, want);

  lower.getWorldPosition(pL);
  hand.getWorldPosition(pH);
  reach.copy(pU).addScaledVector(axis, dist);
  dir.subVectors(pH, pL).normalize();
  want.subVectors(reach, pL).normalize();
  aim(lower, dir, want);

  if (weight < 0.999) {
    upper.quaternion.copy(startUpper).slerp(upper.quaternion.clone(), weight);
    lower.quaternion.copy(startLower).slerp(lower.quaternion.clone(), weight);
    upper.updateMatrixWorld(true);
  }
}

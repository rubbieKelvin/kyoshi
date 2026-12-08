import * as THREE from "three";

const pU = new THREE.Vector3();
const pL = new THREE.Vector3();
const pE = new THREE.Vector3();
const dir = new THREE.Vector3();
const want = new THREE.Vector3();
const axis = new THREE.Vector3();
const bend = new THREE.Vector3();
const reach = new THREE.Vector3();
const sideAxis = new THREE.Vector3();
const qDelta = new THREE.Quaternion();
const qTwist = new THREE.Quaternion();
const qPitch = new THREE.Quaternion();
const qWorld = new THREE.Quaternion();
const qParent = new THREE.Quaternion();
const qSolved = new THREE.Quaternion();
const qEuler = new THREE.Quaternion();
const tmpEuler = new THREE.Euler();

export interface LimbChain {
  upper: THREE.Object3D;
  lower: THREE.Object3D;
  end: THREE.Object3D;
}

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
 * Two-bone limb IK in world space (works for both arms and legs).
 * Moves `end` (wrist or ankle) to `target` (clamped to limb reach), bending the middle joint toward `pole`.
 */
export function solveLimb(limb: LimbChain, target: THREE.Vector3, pole: THREE.Vector3, weight: number): void {
  if (weight <= 0.001) return;
  const { upper, lower, end } = limb;
  const startUpper = upper.quaternion.clone();
  const startLower = lower.quaternion.clone();

  upper.getWorldPosition(pU);
  lower.getWorldPosition(pL);
  end.getWorldPosition(pE);
  const a = pU.distanceTo(pL);
  const b = pL.distanceTo(pE);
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
  bend.copy(pU).addScaledVector(axis, along).addScaledVector(want, height);

  dir.subVectors(pL, pU).normalize();
  want.subVectors(bend, pU).normalize();
  aim(upper, dir, want);

  lower.getWorldPosition(pL);
  end.getWorldPosition(pE);
  reach.copy(pU).addScaledVector(axis, dist);
  dir.subVectors(pE, pL).normalize();
  want.subVectors(reach, pL).normalize();
  aim(lower, dir, want);

  if (weight < 0.999) {
    upper.quaternion.copy(startUpper).slerp(upper.quaternion.clone(), weight);
    lower.quaternion.copy(startLower).slerp(lower.quaternion.clone(), weight);
    upper.updateMatrixWorld(true);
  }
}

export function solveArm(arm: ArmChain, target: THREE.Vector3, pole: THREE.Vector3, weight: number): void {
  solveLimb({ upper: arm.upper, lower: arm.lower, end: arm.hand }, target, pole, weight);
}

/**
 * Pronates/supinates and pitches a hand around the actual world forearm axis after arm IK.
 * `pronation > 0` turns palms down (keyboard); `pronation < 0` turns palms up (book).
 * `handSideX` is +1 for the hand on root +X (left hand) and -1 for root -X (right hand).
 */
export function twistHand(
  lower: THREE.Object3D,
  hand: THREE.Object3D,
  handSideX: number,
  pronation: number,
  wristPitch: number,
  worldUp: THREE.Vector3,
  weight: number,
): void {
  if (weight <= 0.001 || (Math.abs(pronation) < 1e-3 && Math.abs(wristPitch) < 1e-3)) return;
  lower.getWorldPosition(pL);
  hand.getWorldPosition(pE);
  dir.subVectors(pE, pL);
  if (dir.lengthSq() < 1e-6) return;
  dir.normalize();

  qTwist.setFromAxisAngle(dir, handSideX * pronation * weight);
  sideAxis.crossVectors(worldUp, dir);
  if (sideAxis.lengthSq() > 1e-6) {
    sideAxis.normalize();
    qPitch.setFromAxisAngle(sideAxis, -wristPitch * weight);
    qTwist.premultiply(qPitch);
  }

  hand.getWorldQuaternion(qWorld);
  qWorld.premultiply(qTwist);
  if (hand.parent) hand.parent.getWorldQuaternion(qParent);
  else qParent.identity();
  qSolved.copy(qParent).invert().multiply(qWorld);
  hand.quaternion.copy(qSolved);
  hand.updateMatrixWorld(true);
}

/**
 * Aligns the foot (and optional toe bone) relative to the character's ground plane in world space.
 * `pitchX > 0` lifts the heel (keeping toes flexed against the floor); `pitchX < 0` lifts the toes.
 */
export function orientFoot(
  foot: THREE.Object3D,
  toes: THREE.Object3D | undefined,
  restFootWorld: THREE.Quaternion,
  restToesWorld: THREE.Quaternion | undefined,
  rootQuat: THREE.Quaternion,
  pitchX: number,
  yawY: number,
  rollZ: number,
  weight: number,
): void {
  if (weight <= 0.001) return;
  tmpEuler.set(pitchX, yawY, rollZ, "YXZ");
  qEuler.setFromEuler(tmpEuler);
  qWorld.copy(rootQuat).multiply(qEuler).multiply(restFootWorld);
  if (foot.parent) foot.parent.getWorldQuaternion(qParent);
  else qParent.identity();
  qSolved.copy(qParent).invert().multiply(qWorld);
  if (weight >= 0.999) foot.quaternion.copy(qSolved);
  else foot.quaternion.slerp(qSolved, weight);
  foot.updateMatrixWorld(true);

  if (toes && restToesWorld) {
    // When the heel lifts (pitchX > 0), keep toes flat along the ground plane.
    const toePitch = pitchX > 0 ? pitchX * 0.12 : pitchX;
    tmpEuler.set(toePitch, yawY, rollZ, "YXZ");
    qEuler.setFromEuler(tmpEuler);
    qWorld.copy(rootQuat).multiply(qEuler).multiply(restToesWorld);
    if (toes.parent) toes.parent.getWorldQuaternion(qParent);
    else qParent.identity();
    qSolved.copy(qParent).invert().multiply(qWorld);
    if (weight >= 0.999) toes.quaternion.copy(qSolved);
    else toes.quaternion.slerp(qSolved, weight);
    toes.updateMatrixWorld(true);
  }
}

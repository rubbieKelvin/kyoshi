import type { VRM } from "@pixiv/three-vrm";
import type * as THREE from "three";
import type { VrmProfile } from "./vrmCatalog";

export interface BoneRest {
  pos: THREE.Vector3;
  quat: THREE.Quaternion;
  scale: THREE.Vector3;
  worldQuat: THREE.Quaternion;
  parentWorldQuat: THREE.Quaternion;
}

export interface FingerChain {
  proximal?: THREE.Object3D;
  intermediate?: THREE.Object3D;
  distal?: THREE.Object3D;
}

export interface HandFingers {
  thumb: FingerChain;
  index: FingerChain;
  middle: FingerChain;
  ring: FingerChain;
  little: FingerChain;
}

export interface MascotBones {
  hips?: THREE.Object3D;
  spine?: THREE.Object3D;
  chest?: THREE.Object3D;
  upperChest?: THREE.Object3D;
  neck?: THREE.Object3D;
  head?: THREE.Object3D;
  leftEye?: THREE.Object3D;
  rightEye?: THREE.Object3D;
  leftShoulder?: THREE.Object3D;
  leftUpperArm?: THREE.Object3D;
  leftLowerArm?: THREE.Object3D;
  leftHand?: THREE.Object3D;
  rightShoulder?: THREE.Object3D;
  rightUpperArm?: THREE.Object3D;
  rightLowerArm?: THREE.Object3D;
  rightHand?: THREE.Object3D;
  leftUpperLeg?: THREE.Object3D;
  leftLowerLeg?: THREE.Object3D;
  leftFoot?: THREE.Object3D;
  leftToes?: THREE.Object3D;
  rightUpperLeg?: THREE.Object3D;
  rightLowerLeg?: THREE.Object3D;
  rightFoot?: THREE.Object3D;
  rightToes?: THREE.Object3D;
  leftFingers?: HandFingers;
  rightFingers?: HandFingers;
  braids: THREE.Object3D[];
  bag?: THREE.Object3D;
}

export interface RigAnatomy {
  armLen: number;
  legLen: number;
  shoulderWidth: number;
  hipWidth: number;
  /** Front surface of the torso in root space. */
  chestFrontZ: number;
  /** Front surface of the face/head in root space. */
  faceFrontZ: number;
  /** Mouth/chin height in root space. */
  mouthY: number;
  /** Eye height in root space. */
  eyeY: number;
  /** Half-width of the head around temple/ear height in root space. */
  headHalfWidth: number;
  /** Top of the head crown in root space. */
  crownY: number;
  hasEyeBones: boolean;
}

export interface FaceControls {
  leftEye?: THREE.Object3D;
  rightEye?: THREE.Object3D;
  leftBrow?: THREE.Object3D;
  rightBrow?: THREE.Object3D;
  mouth?: THREE.Object3D;
}

export interface MascotRig {
  root: THREE.Group;
  bones: MascotBones;
  face: FaceControls;
  restPoses: Map<THREE.Object3D, BoneRest>;
  rightHandSocket: THREE.Object3D;
  leftHandSocket: THREE.Object3D;
  chestSocket: THREE.Object3D;
  headSocket: THREE.Object3D;
  headTopAnchor: THREE.Object3D;
  hipsPosScale: number;
  anatomy?: RigAnatomy;
  vrm?: VRM;
  profile?: VrmProfile;
  mixer?: THREE.AnimationMixer;
  isExternalGlb: boolean;
  dispose: () => void;
}

import type * as THREE from "three";

export interface BoneRest {
  pos: THREE.Vector3;
  quat: THREE.Quaternion;
  scale: THREE.Vector3;
  worldQuat: THREE.Quaternion;
  parentWorldQuat: THREE.Quaternion;
}

export interface MascotBones {
  hips?: THREE.Bone;
  spine?: THREE.Bone;
  chest?: THREE.Bone;
  neck?: THREE.Bone;
  head?: THREE.Bone;
  leftShoulder?: THREE.Bone;
  leftUpperArm?: THREE.Bone;
  leftLowerArm?: THREE.Bone;
  leftHand?: THREE.Bone;
  rightShoulder?: THREE.Bone;
  rightUpperArm?: THREE.Bone;
  rightLowerArm?: THREE.Bone;
  rightHand?: THREE.Bone;
  leftUpperLeg?: THREE.Bone;
  leftLowerLeg?: THREE.Bone;
  leftFoot?: THREE.Bone;
  rightUpperLeg?: THREE.Bone;
  rightLowerLeg?: THREE.Bone;
  rightFoot?: THREE.Bone;
  braids: THREE.Bone[];
  bag?: THREE.Bone;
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
  mixer?: THREE.AnimationMixer;
  isExternalGlb: boolean;
  dispose: () => void;
}

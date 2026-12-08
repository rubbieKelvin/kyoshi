import { VRMHumanBoneName, VRMLoaderPlugin, VRMUtils, type VRM } from "@pixiv/three-vrm";
import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { createProceduralCharacter } from "./proceduralCharacter";
import { createRubbieKelvinCharacter } from "./rubbieKelvinCharacter";
import type { BoneRest, FingerChain, HandFingers, MascotBones, MascotRig, RigAnatomy } from "./rig";
import { getVrmProfile, type VrmProfile } from "./vrmCatalog";

const TARGET_HEIGHT = 1.68;

function captureRestPoses(root: THREE.Object3D): Map<THREE.Object3D, BoneRest> {
  root.updateMatrixWorld(true);
  const restPoses = new Map<THREE.Object3D, BoneRest>();
  root.traverse((obj) => {
    const worldQuat = new THREE.Quaternion();
    const parentWorldQuat = new THREE.Quaternion();
    obj.getWorldQuaternion(worldQuat);
    if (obj.parent) obj.parent.getWorldQuaternion(parentWorldQuat);
    restPoses.set(obj, {
      pos: obj.position.clone(),
      quat: obj.quaternion.clone(),
      scale: obj.scale.clone(),
      worldQuat,
      parentWorldQuat,
    });
  });
  return restPoses;
}

async function probeAsset(url: string): Promise<boolean> {
  try {
    const res = await fetch(url, { method: "HEAD" });
    const ct = res.headers.get("content-type") ?? "";
    return res.ok && !ct.includes("text/html");
  } catch {
    return false;
  }
}

function getFingerChain(
  vrm: VRM,
  p: VRMHumanBoneName,
  i: VRMHumanBoneName,
  d: VRMHumanBoneName,
): FingerChain {
  return {
    proximal: vrm.humanoid.getNormalizedBoneNode(p) ?? undefined,
    intermediate: vrm.humanoid.getNormalizedBoneNode(i) ?? undefined,
    distal: vrm.humanoid.getNormalizedBoneNode(d) ?? undefined,
  };
}

function mapVrmBones(vrm: VRM): MascotBones {
  const b = (name: VRMHumanBoneName) => vrm.humanoid.getNormalizedBoneNode(name) ?? undefined;
  const leftFingers: HandFingers = {
    thumb: getFingerChain(vrm, VRMHumanBoneName.LeftThumbMetacarpal, VRMHumanBoneName.LeftThumbProximal, VRMHumanBoneName.LeftThumbDistal),
    index: getFingerChain(vrm, VRMHumanBoneName.LeftIndexProximal, VRMHumanBoneName.LeftIndexIntermediate, VRMHumanBoneName.LeftIndexDistal),
    middle: getFingerChain(vrm, VRMHumanBoneName.LeftMiddleProximal, VRMHumanBoneName.LeftMiddleIntermediate, VRMHumanBoneName.LeftMiddleDistal),
    ring: getFingerChain(vrm, VRMHumanBoneName.LeftRingProximal, VRMHumanBoneName.LeftRingIntermediate, VRMHumanBoneName.LeftRingDistal),
    little: getFingerChain(vrm, VRMHumanBoneName.LeftLittleProximal, VRMHumanBoneName.LeftLittleIntermediate, VRMHumanBoneName.LeftLittleDistal),
  };
  const rightFingers: HandFingers = {
    thumb: getFingerChain(vrm, VRMHumanBoneName.RightThumbMetacarpal, VRMHumanBoneName.RightThumbProximal, VRMHumanBoneName.RightThumbDistal),
    index: getFingerChain(vrm, VRMHumanBoneName.RightIndexProximal, VRMHumanBoneName.RightIndexIntermediate, VRMHumanBoneName.RightIndexDistal),
    middle: getFingerChain(vrm, VRMHumanBoneName.RightMiddleProximal, VRMHumanBoneName.RightMiddleIntermediate, VRMHumanBoneName.RightMiddleDistal),
    ring: getFingerChain(vrm, VRMHumanBoneName.RightRingProximal, VRMHumanBoneName.RightRingIntermediate, VRMHumanBoneName.RightRingDistal),
    little: getFingerChain(vrm, VRMHumanBoneName.RightLittleProximal, VRMHumanBoneName.RightLittleIntermediate, VRMHumanBoneName.RightLittleDistal),
  };

  return {
    hips: b(VRMHumanBoneName.Hips),
    spine: b(VRMHumanBoneName.Spine),
    chest: b(VRMHumanBoneName.Chest) ?? b(VRMHumanBoneName.Spine),
    upperChest: b(VRMHumanBoneName.UpperChest),
    neck: b(VRMHumanBoneName.Neck),
    head: b(VRMHumanBoneName.Head),
    leftEye: b(VRMHumanBoneName.LeftEye),
    rightEye: b(VRMHumanBoneName.RightEye),
    leftShoulder: b(VRMHumanBoneName.LeftShoulder),
    leftUpperArm: b(VRMHumanBoneName.LeftUpperArm),
    leftLowerArm: b(VRMHumanBoneName.LeftLowerArm),
    leftHand: b(VRMHumanBoneName.LeftHand),
    rightShoulder: b(VRMHumanBoneName.RightShoulder),
    rightUpperArm: b(VRMHumanBoneName.RightUpperArm),
    rightLowerArm: b(VRMHumanBoneName.RightLowerArm),
    rightHand: b(VRMHumanBoneName.RightHand),
    leftUpperLeg: b(VRMHumanBoneName.LeftUpperLeg),
    leftLowerLeg: b(VRMHumanBoneName.LeftLowerLeg),
    leftFoot: b(VRMHumanBoneName.LeftFoot),
    leftToes: b(VRMHumanBoneName.LeftToes),
    rightUpperLeg: b(VRMHumanBoneName.RightUpperLeg),
    rightLowerLeg: b(VRMHumanBoneName.RightLowerLeg),
    rightFoot: b(VRMHumanBoneName.RightFoot),
    rightToes: b(VRMHumanBoneName.RightToes),
    leftFingers,
    rightFingers,
    braids: [],
  };
}

function measureAnatomy(root: THREE.Object3D, bones: MascotBones, profile: VrmProfile): RigAnatomy {
  const at = (o?: THREE.Object3D) => (o ? root.worldToLocal(o.getWorldPosition(new THREE.Vector3())) : null);
  const seg = (a?: THREE.Object3D, b?: THREE.Object3D, c?: THREE.Object3D) => {
    const pa = at(a);
    const pb = at(b);
    const pc = at(c);
    return pa && pb && pc ? pa.distanceTo(pb) + pb.distanceTo(pc) : 0;
  };

  const hips = at(bones.hips);
  const neck = at(bones.neck) ?? at(bones.head);
  const head = at(bones.head);
  const lSh = at(bones.leftUpperArm);
  const rSh = at(bones.rightUpperArm);
  const lLeg = at(bones.leftUpperLeg);
  const rLeg = at(bones.rightUpperLeg);

  const armL = seg(bones.leftUpperArm, bones.leftLowerArm, bones.leftHand);
  const armR = seg(bones.rightUpperArm, bones.rightLowerArm, bones.rightHand);
  const armLen = (armL + armR) * 0.5 || 0.45;

  const legL = seg(bones.leftUpperLeg, bones.leftLowerLeg, bones.leftFoot);
  const legR = seg(bones.rightUpperLeg, bones.rightLowerLeg, bones.rightFoot);
  const legLen = (legL + legR) * 0.5 || 0.6;

  const shoulderWidth = lSh && rSh ? Math.abs(lSh.x - rSh.x) : 0.3;
  const hipWidth = lLeg && rLeg ? Math.abs(lLeg.x - rLeg.x) : 0.18;

  let chestFrontZ = (lSh?.z ?? 0) + 0.12;
  let faceFrontZ = (head?.z ?? 0) + 0.14;
  let headHalfWidth = 0.16;
  let crownY = (head?.y ?? 1.2) + 0.22;

  const v = new THREE.Vector3();
  root.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (!mesh.isMesh || !mesh.geometry?.attributes?.position) return;
    const skinned = obj as THREE.SkinnedMesh;
    if (skinned.isSkinnedMesh) skinned.skeleton?.update();
    const pos = mesh.geometry.attributes.position;
    const step = Math.max(1, Math.floor(pos.count / 1600));
    for (let i = 0; i < pos.count; i += step) {
      v.fromBufferAttribute(pos, i);
      if (skinned.isSkinnedMesh && typeof skinned.applyBoneTransform === "function") {
        skinned.applyBoneTransform(i, v);
      }
      mesh.localToWorld(v);
      root.worldToLocal(v);

      if (hips && neck && v.y >= hips.y + 0.02 && v.y <= neck.y && Math.abs(v.x) <= shoulderWidth * 0.46) {
        if (v.z > chestFrontZ) chestFrontZ = v.z;
      }
      if (head && v.y >= head.y - 0.03 && v.y <= head.y + 0.3 && Math.abs(v.x) <= 0.22) {
        if (v.z > faceFrontZ) faceFrontZ = v.z;
      }
      if (head && v.y >= head.y - 0.02 && v.y <= head.y + 0.24 && Math.abs(v.z - head.z) <= 0.18) {
        if (Math.abs(v.x) > headHalfWidth) headHalfWidth = Math.abs(v.x);
      }
      if (head && Math.abs(v.x) <= 0.12 && Math.abs(v.z - head.z) <= 0.14) {
        if (v.y > crownY) crownY = v.y;
      }
    }
  });

  chestFrontZ += profile.chestPad ?? 0;
  const headBaseY = head?.y ?? 1.1;
  const faceHeight = Math.min(0.45, Math.max(0.18, crownY - headBaseY));

  return {
    armLen,
    legLen,
    shoulderWidth,
    hipWidth,
    chestFrontZ,
    faceFrontZ,
    mouthY: headBaseY + faceHeight * 0.1,
    eyeY: headBaseY + faceHeight * 0.32,
    headHalfWidth,
    crownY,
    hasEyeBones: Boolean(bones.leftEye && bones.rightEye),
  };
}

function finalizeVrmRig(vrm: VRM, modelFile: string): MascotRig {
  VRMUtils.rotateVRM0(vrm);

  const model = vrm.scene;
  const box = new THREE.Box3().setFromObject(model);
  const size = new THREE.Vector3();
  box.getSize(size);
  const scale = size.y > 0.001 ? TARGET_HEIGHT / size.y : 1;
  model.scale.multiplyScalar(scale);

  const scaledBox = new THREE.Box3().setFromObject(model);
  const center = new THREE.Vector3();
  scaledBox.getCenter(center);
  model.position.x -= center.x;
  model.position.z -= center.z;
  model.position.y -= scaledBox.min.y;

  const root = new THREE.Group();
  root.add(model);

  const bones = mapVrmBones(vrm);
  const profile = getVrmProfile(modelFile);

  // Relax VRM T-pose arms down to natural standing rest pose before capturing restPoses
  if (bones.leftUpperArm) bones.leftUpperArm.rotation.z = profile.armRelaxZ;
  if (bones.rightUpperArm) bones.rightUpperArm.rotation.z = -profile.armRelaxZ;

  const restPoses = captureRestPoses(root);
  const anatomy = measureAnatomy(root, bones, profile);

  const attachSocket = (parent: THREE.Object3D, worldOffset: THREE.Vector3): THREE.Object3D => {
    const socket = new THREE.Object3D();
    const invScale = scale > 0.001 ? 1 / scale : 1;
    socket.scale.setScalar(invScale);
    const parentWorldQuat = new THREE.Quaternion();
    parent.getWorldQuaternion(parentWorldQuat);
    const invQuat = parentWorldQuat.clone().invert();
    socket.quaternion.copy(invQuat);
    socket.position.copy(worldOffset).applyQuaternion(invQuat).multiplyScalar(invScale);
    parent.add(socket);
    return socket;
  };

  const rightHandSocket = attachSocket(bones.rightHand ?? bones.chest ?? root, new THREE.Vector3(0, -0.02, 0.08));
  const leftHandSocket = attachSocket(bones.leftHand ?? bones.chest ?? root, new THREE.Vector3(0, -0.02, 0.08));
  const chestSocket = attachSocket(bones.chest ?? root, new THREE.Vector3(0, -0.04, 0.44));
  const headSocket = attachSocket(bones.head ?? root, new THREE.Vector3(0, profile.headphoneY ?? 0.16, 0));

  const headTopAnchor = new THREE.Object3D();
  headTopAnchor.position.set(0, TARGET_HEIGHT + 0.15, 0);
  root.add(headTopAnchor);

  const dispose = () => {
    VRMUtils.deepDispose(vrm.scene);
  };

  return {
    root,
    bones,
    face: {},
    restPoses,
    rightHandSocket,
    leftHandSocket,
    chestSocket,
    headSocket,
    headTopAnchor,
    hipsPosScale: scale,
    anatomy,
    vrm,
    profile,
    isExternalGlb: true,
    dispose,
  };
}

export async function loadMascotRig(modelFile = "AstroNacho_VRM.vrm"): Promise<MascotRig> {
  if (modelFile === "RubbieKelvin_Procedural") {
    return createRubbieKelvinCharacter(getVrmProfile(modelFile));
  }
  const url = `/mascot/vrms/${encodeURIComponent(modelFile)}`;
  try {
    if (await probeAsset(url)) {
      const loader = new GLTFLoader();
      loader.register((parser) => new VRMLoaderPlugin(parser));
      const gltf = await loader.loadAsync(url);
      const vrm = gltf.userData.vrm as VRM | undefined;
      if (vrm) {
        return finalizeVrmRig(vrm, modelFile);
      }
    }
  } catch (err) {
    console.warn(`Failed to load VRM ${modelFile}, falling back to procedural character:`, err);
  }
  return createProceduralCharacter();
}

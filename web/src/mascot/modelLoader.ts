import * as THREE from "three";
import { FBXLoader } from "three/examples/jsm/loaders/FBXLoader.js";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { createProceduralCharacter } from "./proceduralCharacter";
import type { BoneRest, MascotBones, MascotRig } from "./rig";

const FBX_URL = "/mascot/Astrodisco.fbx";
const GLB_URL = "/mascot/model.glb";
const TARGET_HEIGHT = 1.68;

function normalizeBoneName(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]/g, "");
}

function matchBone(bones: THREE.Bone[], candidates: string[]): THREE.Bone | undefined {
  for (const cand of candidates) {
    const exact = bones.find((b) => normalizeBoneName(b.name) === cand);
    if (exact) return exact;
  }
  for (const cand of candidates) {
    const partial = bones.find((b) => normalizeBoneName(b.name).includes(cand));
    if (partial) return partial;
  }
  return undefined;
}

function mapHumanoidBones(root: THREE.Object3D): MascotBones {
  const all: THREE.Bone[] = [];
  root.traverse((obj) => {
    if ((obj as THREE.Bone).isBone) all.push(obj as THREE.Bone);
  });
  return {
    hips: matchBone(all, ["mixamorighips", "hips", "pelvis", "root"]),
    spine: matchBone(all, ["mixamorigspine", "spine", "spine1"]),
    chest: matchBone(all, ["mixamorigspine2", "upperchest", "chest", "spine2"]),
    neck: matchBone(all, ["mixamorigneck", "neck"]),
    head: matchBone(all, ["mixamorighead", "head"]),
    leftShoulder: matchBone(all, ["mixamorigleftshoulder", "leftshoulder", "shoulderl"]),
    leftUpperArm: matchBone(all, ["mixamorigleftarm", "leftupperarm", "leftarm", "upperarml"]),
    leftLowerArm: matchBone(all, ["mixamorigleftforearm", "leftlowerarm", "leftforearm", "lowerarml"]),
    leftHand: matchBone(all, ["mixamoriglefthand", "lefthand", "handl"]),
    rightShoulder: matchBone(all, ["mixamorigrightshoulder", "rightshoulder", "shoulderr"]),
    rightUpperArm: matchBone(all, ["mixamorigrightarm", "rightupperarm", "rightarm", "upperarmr"]),
    rightLowerArm: matchBone(all, ["mixamorigrightforearm", "rightlowerarm", "rightforearm", "lowerarmr"]),
    rightHand: matchBone(all, ["mixamorigrighthand", "righthand", "handr"]),
    leftUpperLeg: matchBone(all, ["mixamorigleftupleg", "leftupperleg", "leftupleg", "leftthigh", "upperlegl"]),
    leftLowerLeg: matchBone(all, ["mixamorigleftleg", "leftlowerleg", "leftleg", "leftshin", "lowerlegl"]),
    leftFoot: matchBone(all, ["mixamorigleftfoot", "leftfoot", "footl"]),
    rightUpperLeg: matchBone(all, ["mixamorigrightupleg", "rightupperleg", "rightupleg", "rightthigh", "upperlegr"]),
    rightLowerLeg: matchBone(all, ["mixamorigrightleg", "rightlowerleg", "rightleg", "rightshin", "lowerlegr"]),
    rightFoot: matchBone(all, ["mixamorigrightfoot", "rightfoot", "footr"]),
    braids: all.filter((b) => {
      const n = normalizeBoneName(b.name);
      return n.includes("braid") || n.includes("hair");
    }),
  };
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

function relaxWideArmPose(root: THREE.Object3D, bones: MascotBones): void {
  if (!bones.leftUpperArm || !bones.leftLowerArm || !bones.rightUpperArm || !bones.rightLowerArm) return;
  root.updateMatrixWorld(true);
  const pUpper = new THREE.Vector3();
  const pLower = new THREE.Vector3();
  bones.leftUpperArm.getWorldPosition(pUpper);
  bones.leftLowerArm.getWorldPosition(pLower);
  const dx = Math.abs(pLower.x - pUpper.x);
  const dy = Math.abs(pLower.y - pUpper.y);
  // Wide T-pose / A-pose: lower arms closer to hips before recording rest pose
  if (dx <= dy * 0.45) return;

  const rest = captureRestPoses(root);
  const rotateCharZ = (bone: THREE.Bone, rz: number) => {
    const r = rest.get(bone);
    if (!r) return;
    const d = new THREE.Quaternion().setFromEuler(new THREE.Euler(0, 0, rz, "XYZ"));
    const targetWorld = d.multiply(r.worldQuat.clone());
    bone.quaternion.copy(r.parentWorldQuat.clone().invert().multiply(targetWorld));
  };
  rotateCharZ(bones.leftUpperArm, -0.82);
  rotateCharZ(bones.rightUpperArm, 0.82);
  root.updateMatrixWorld(true);
}

function createToonGradient(): THREE.DataTexture {
  const colors = new Uint8Array([140, 205, 255]);
  const tex = new THREE.DataTexture(colors, 3, 1, THREE.RedFormat);
  tex.minFilter = THREE.NearestFilter;
  tex.magFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  tex.needsUpdate = true;
  return tex;
}

function finalizeExternalRig(
  model: THREE.Object3D,
  animations: THREE.AnimationClip[],
  fallbackTextureFix: boolean,
): MascotRig {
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

  let gradient: THREE.DataTexture | undefined;
  if (fallbackTextureFix) {
    gradient = createToonGradient();
    model.traverse((obj) => {
      if (!(obj as THREE.Mesh).isMesh) return;
      const mesh = obj as THREE.Mesh;
      const fixMat = (mat: THREE.Material): THREE.Material => {
        const phong = mat as THREE.MeshPhongMaterial;
        const hasLoadedMap = Boolean(phong.map && phong.map.image);
        if (hasLoadedMap && phong.map) {
          phong.map.colorSpace = THREE.SRGBColorSpace;
          phong.color?.setHex(0xffffff);
          return mat;
        }
        mat.dispose();
        return new THREE.MeshToonMaterial({
          color: 0xe6ddd2,
          gradientMap: gradient,
        });
      };
      if (Array.isArray(mesh.material)) mesh.material = mesh.material.map(fixMat);
      else if (mesh.material) mesh.material = fixMat(mesh.material);
    });
  }

  const root = new THREE.Group();
  root.add(model);

  const bones = mapHumanoidBones(model);
  relaxWideArmPose(root, bones);
  const restPoses = captureRestPoses(root);

  const attachSocket = (parent: THREE.Object3D, localOffset: THREE.Vector3): THREE.Object3D => {
    const socket = new THREE.Object3D();
    const invScale = scale > 0.001 ? 1 / scale : 1;
    socket.scale.setScalar(invScale);
    const parentWorldQuat = new THREE.Quaternion();
    parent.getWorldQuaternion(parentWorldQuat);
    socket.quaternion.copy(parentWorldQuat.invert());
    socket.position.copy(localOffset).multiplyScalar(invScale);
    parent.add(socket);
    return socket;
  };

  const rightHandSocket = attachSocket(bones.rightHand ?? bones.chest ?? root, new THREE.Vector3(0, -0.04, 0.05));
  const leftHandSocket = attachSocket(bones.leftHand ?? bones.chest ?? root, new THREE.Vector3(0, -0.04, 0.05));
  const chestSocket = attachSocket(bones.chest ?? root, new THREE.Vector3(0, 0.06, 0.34));
  const headSocket = attachSocket(bones.head ?? root, new THREE.Vector3(0, 0.22, 0));

  const headTopAnchor = new THREE.Object3D();
  headTopAnchor.position.set(0, TARGET_HEIGHT + 0.15, 0);
  root.add(headTopAnchor);

  const playableClip = animations.find((clip) => clip.duration > 0.1);
  const mixer = playableClip ? new THREE.AnimationMixer(model) : undefined;
  if (mixer && playableClip) {
    mixer.clipAction(playableClip).play();
  }

  const dispose = () => {
    mixer?.stopAllAction();
    gradient?.dispose();
    root.traverse((obj) => {
      if ((obj as THREE.Mesh).isMesh) {
        const m = obj as THREE.Mesh;
        m.geometry?.dispose();
        if (Array.isArray(m.material)) m.material.forEach((mat) => mat.dispose());
        else m.material?.dispose();
      }
    });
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
    mixer,
    isExternalGlb: true,
    dispose,
  };
}

export async function loadMascotRig(): Promise<MascotRig> {
  try {
    if (await probeAsset(FBX_URL)) {
      const hasTexture27 = await probeAsset("/mascot/texture_27.png");
      const manager = new THREE.LoadingManager();
      const loader = new FBXLoader(manager);
      loader.setResourcePath("/mascot/");
      const group = await loader.loadAsync(FBX_URL);
      return finalizeExternalRig(group, group.animations, !hasTexture27);
    }

    if (await probeAsset(GLB_URL)) {
      const loader = new GLTFLoader();
      const gltf = await loader.loadAsync(GLB_URL);
      return finalizeExternalRig(gltf.scene, gltf.animations, false);
    }
  } catch {
    return createProceduralCharacter();
  }
  return createProceduralCharacter();
}

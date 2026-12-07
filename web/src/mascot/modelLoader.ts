import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { createProceduralCharacter } from "./proceduralCharacter";
import type { BoneRest, MascotBones, MascotRig } from "./rig";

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
    hips: matchBone(all, ["hips", "pelvis", "root"]),
    spine: matchBone(all, ["spine", "spine1"]),
    chest: matchBone(all, ["upperchest", "chest", "spine2"]),
    neck: matchBone(all, ["neck"]),
    head: matchBone(all, ["head"]),
    leftShoulder: matchBone(all, ["leftshoulder", "shoulderl"]),
    leftUpperArm: matchBone(all, ["leftupperarm", "leftarm", "upperarml"]),
    leftLowerArm: matchBone(all, ["leftlowerarm", "leftforearm", "lowerarml"]),
    leftHand: matchBone(all, ["lefthand", "handl"]),
    rightShoulder: matchBone(all, ["rightshoulder", "shoulderr"]),
    rightUpperArm: matchBone(all, ["rightupperarm", "rightarm", "upperarmr"]),
    rightLowerArm: matchBone(all, ["rightlowerarm", "rightforearm", "lowerarmr"]),
    rightHand: matchBone(all, ["righthand", "handr"]),
    leftUpperLeg: matchBone(all, ["leftupperleg", "leftupleg", "leftthigh", "upperlegl"]),
    leftLowerLeg: matchBone(all, ["leftlowerleg", "leftleg", "leftshin", "lowerlegl"]),
    leftFoot: matchBone(all, ["leftfoot", "footl"]),
    rightUpperLeg: matchBone(all, ["rightupperleg", "rightupleg", "rightthigh", "upperlegr"]),
    rightLowerLeg: matchBone(all, ["rightlowerleg", "rightleg", "rightshin", "lowerlegr"]),
    rightFoot: matchBone(all, ["rightfoot", "footr"]),
    braids: all.filter((b) => normalizeBoneName(b.name).includes("braid") || normalizeBoneName(b.name).includes("hair")),
  };
}

export async function loadMascotRig(): Promise<MascotRig> {
  try {
    const headRes = await fetch(GLB_URL, { method: "HEAD" });
    const contentType = headRes.headers.get("content-type") ?? "";
    if (!headRes.ok || contentType.includes("text/html")) {
      return createProceduralCharacter();
    }
    const loader = new GLTFLoader();
    const gltf = await loader.loadAsync(GLB_URL);
    const model = gltf.scene;

    // Normalize scale & ground at y = 0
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

    const bones = mapHumanoidBones(model);
    const restPoses = new Map<THREE.Object3D, BoneRest>();
    root.traverse((obj) => {
      restPoses.set(obj, {
        pos: obj.position.clone(),
        quat: obj.quaternion.clone(),
        scale: obj.scale.clone(),
      });
    });

    const rightHandSocket = new THREE.Object3D();
    (bones.rightHand ?? bones.chest ?? root).add(rightHandSocket);
    const leftHandSocket = new THREE.Object3D();
    (bones.leftHand ?? bones.chest ?? root).add(leftHandSocket);
    const chestSocket = new THREE.Object3D();
    chestSocket.position.set(0, 0.05, 0.3);
    (bones.chest ?? root).add(chestSocket);
    const headSocket = new THREE.Object3D();
    (bones.head ?? root).add(headSocket);
    const headTopAnchor = new THREE.Object3D();
    headTopAnchor.position.set(0, TARGET_HEIGHT + 0.15, 0);
    root.add(headTopAnchor);

    const mixer = gltf.animations.length > 0 ? new THREE.AnimationMixer(model) : undefined;
    if (mixer && gltf.animations[0]) {
      mixer.clipAction(gltf.animations[0]).play();
    }

    const dispose = () => {
      mixer?.stopAllAction();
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
      mixer,
      isExternalGlb: true,
      dispose,
    };
  } catch {
    return createProceduralCharacter();
  }
}

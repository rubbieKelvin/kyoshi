import * as THREE from "three";
import type { BoneRest, MascotBones, MascotRig, RigAnatomy } from "./rig";
import type { VrmProfile } from "./vrmCatalog";

const PALETTE = {
  skin: 0x866150,
  skinPalm: 0x997260,
  nail: 0xdcc0aa,
  hair: 0x16161a,
  headphoneBody: 0x262d28,
  headphonePad: 0x141715,
  eyeWhite: 0xfefefe,
  pupil: 0x141418,
  brow: 0x16161a,
  hoodie: 0x1c1d22,
  hoodieCuff: 0x131418,
  hoodieStripe: 0xf1f5f9,
  undershirt: 0xe2e8f0,
  shorts: 0xef4b29,
  shortsShade: 0xd13819,
  backpack: 0x9fd0c4,
  backpackTrim: 0x324248,
  backpackPocket: 0x76a398,
  strap: 0x1b1c21,
  bottleBody: 0xeef3f6,
  bottleLiquid: 0xd06229,
  bottleCap: 0xe2641a,
  shoe: 0x1f2026,
  shoeSole: 0xf1f5f9,
};

function softMat(color: number, roughness = 0.78, metalness = 0.02): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({ color, roughness, metalness });
}

function recordRest(obj: THREE.Object3D, map: Map<THREE.Object3D, BoneRest>): void {
  const worldQuat = new THREE.Quaternion();
  const parentWorldQuat = new THREE.Quaternion();
  obj.getWorldQuaternion(worldQuat);
  if (obj.parent) obj.parent.getWorldQuaternion(parentWorldQuat);
  map.set(obj, {
    pos: obj.position.clone(),
    quat: obj.quaternion.clone(),
    scale: obj.scale.clone(),
    worldQuat,
    parentWorldQuat,
  });
}

/**
 * Builds the 3D "Rubbie Kelvin" character in a smooth, rounded chibi 3D style matching Leaf Boy:
 * soft PBR shading without jagged outlines, capsule limbs for fluid IK bending,
 * curly afro, over-ear headphones, black hoodie with white sleeve stripes & drawstrings,
 * red-orange shorts, and mint backpack with side water bottle.
 */
export function createRubbieKelvinCharacter(profile?: VrmProfile): MascotRig {
  const root = new THREE.Group();
  const restPoses = new Map<THREE.Object3D, BoneRest>();

  const skinMat = softMat(PALETTE.skin, 0.72);
  const palmMat = softMat(PALETTE.skinPalm, 0.72);
  const nailMat = softMat(PALETTE.nail, 0.5);
  const hairMat = softMat(PALETTE.hair, 0.92);
  const hpBodyMat = softMat(PALETTE.headphoneBody, 0.45, 0.12);
  const hpPadMat = softMat(PALETTE.headphonePad, 0.85);
  const eyeWhiteMat = softMat(PALETTE.eyeWhite, 0.35);
  const pupilMat = softMat(PALETTE.pupil, 0.2);
  const browMat = softMat(PALETTE.brow, 0.85);
  const hoodieMat = softMat(PALETTE.hoodie, 0.85);
  const cuffMat = softMat(PALETTE.hoodieCuff, 0.88);
  const stripeMat = softMat(PALETTE.hoodieStripe, 0.75);
  const shirtMat = softMat(PALETTE.undershirt, 0.8);
  const shortsMat = softMat(PALETTE.shorts, 0.8);
  const shortsTrimMat = softMat(PALETTE.shortsShade, 0.82);
  const packMat = softMat(PALETTE.backpack, 0.75);
  const packTrimMat = softMat(PALETTE.backpackTrim, 0.6);
  const packPocketMat = softMat(PALETTE.backpackPocket, 0.82);
  const strapMat = softMat(PALETTE.strap, 0.82);
  const bottleMat = new THREE.MeshStandardMaterial({
    color: PALETTE.bottleBody,
    roughness: 0.25,
    metalness: 0.05,
    transparent: true,
    opacity: 0.85,
  });
  const liquidMat = softMat(PALETTE.bottleLiquid, 0.35);
  const capMat = softMat(PALETTE.bottleCap, 0.45);
  const shoeMat = softMat(PALETTE.shoe, 0.75);
  const soleMat = softMat(PALETTE.shoeSole, 0.7);

  // Bone hierarchy (feet planted cleanly at y = 0)
  const hips = new THREE.Bone();
  hips.position.set(0, 0.72, 0);
  root.add(hips);

  const spine = new THREE.Bone();
  spine.position.set(0, 0.08, 0);
  hips.add(spine);

  const chest = new THREE.Bone();
  chest.position.set(0, 0.21, 0);
  spine.add(chest);

  const neck = new THREE.Bone();
  neck.position.set(0, 0.2, 0);
  chest.add(neck);

  const head = new THREE.Bone();
  head.position.set(0, 0.1, 0);
  neck.add(head);

  // --- Pelvis / Red-Orange Shorts ---
  const pelvisMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.185, 0.195, 0.1, 18), shortsMat);
  pelvisMesh.scale.set(1.05, 1, 0.8);
  pelvisMesh.position.set(0, -0.01, 0);
  hips.add(pelvisMesh);

  for (const side of [-1, 1]) {
    const pocket = new THREE.Mesh(new THREE.BoxGeometry(0.02, 0.065, 0.085), shortsTrimMat);
    pocket.position.set(side * 0.19, -0.015, 0.015);
    hips.add(pocket);
  }

  // --- Torso / Soft Rounded Black Hoodie ---
  const torsoMesh = new THREE.Mesh(new THREE.CapsuleGeometry(0.185, 0.24, 12, 20), hoodieMat);
  torsoMesh.position.set(0, 0.11, 0);
  torsoMesh.scale.set(1.08, 1, 0.82);
  spine.add(torsoMesh);

  const hoodieHem = new THREE.Mesh(new THREE.TorusGeometry(0.175, 0.036, 10, 22), cuffMat);
  hoodieHem.position.set(0, -0.055, 0);
  hoodieHem.rotation.x = Math.PI / 2;
  hoodieHem.scale.set(1.08, 0.82, 1);
  spine.add(hoodieHem);

  // White undershirt collar peek + rounded hood collar
  const collarPeek = new THREE.Mesh(new THREE.TorusGeometry(0.078, 0.02, 8, 18), shirtMat);
  collarPeek.position.set(0, 0.185, 0.03);
  collarPeek.rotation.x = Math.PI / 2 + 0.22;
  chest.add(collarPeek);

  const hoodCollar = new THREE.Mesh(new THREE.TorusGeometry(0.13, 0.042, 10, 20), hoodieMat);
  hoodCollar.position.set(0, 0.175, -0.025);
  hoodCollar.rotation.x = Math.PI / 2 + 0.18;
  chest.add(hoodCollar);

  // Two clean vertical white drawstrings
  for (const side of [-1, 1]) {
    const string = new THREE.Mesh(new THREE.CapsuleGeometry(0.008, 0.1, 6, 8), stripeMat);
    string.position.set(side * 0.042, 0.1, 0.16);
    string.rotation.z = side * 0.08;
    chest.add(string);
  }

  // --- Mint-Teal Backpack with Side Water Bottle ---
  const bagBone = new THREE.Bone();
  chest.add(bagBone);

  for (const side of [-1, 1]) {
    const strap = new THREE.Mesh(new THREE.TorusGeometry(0.135, 0.022, 8, 18, Math.PI * 1.1), strapMat);
    strap.position.set(side * 0.125, 0.06, 0.01);
    strap.rotation.y = Math.PI / 2;
    bagBone.add(strap);
  }

  const packMain = new THREE.Mesh(new THREE.CapsuleGeometry(0.16, 0.16, 12, 20), packMat);
  packMain.position.set(0, 0.01, -0.22);
  packMain.scale.set(1.12, 1, 0.72);
  bagBone.add(packMain);

  const packSeam = new THREE.Mesh(new THREE.TorusGeometry(0.14, 0.009, 6, 18), packTrimMat);
  packSeam.position.set(0, 0.11, -0.225);
  packSeam.rotation.x = Math.PI / 2 - 0.18;
  packSeam.scale.set(1.1, 0.75, 1);
  bagBone.add(packSeam);

  // Side mesh pocket + clear water bottle with orange liquid & cap
  const pocket = new THREE.Mesh(new THREE.CylinderGeometry(0.052, 0.046, 0.12, 12), packPocketMat);
  pocket.position.set(0.19, -0.065, -0.21);
  bagBone.add(pocket);

  const bottle = new THREE.Mesh(new THREE.CapsuleGeometry(0.038, 0.1, 8, 14), bottleMat);
  bottle.position.set(0.19, 0.025, -0.21);
  bagBone.add(bottle);

  const liquid = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.036, 0.075, 12), liquidMat);
  liquid.position.set(0.19, -0.005, -0.21);
  bagBone.add(liquid);

  const bottleCap = new THREE.Mesh(new THREE.CylinderGeometry(0.018, 0.02, 0.028, 10), capMat);
  bottleCap.position.set(0.19, 0.11, -0.21);
  bagBone.add(bottleCap);

  // --- Neck & Rounded Chibi Head ---
  const neckMesh = new THREE.Mesh(new THREE.CapsuleGeometry(0.048, 0.08, 8, 12), skinMat);
  neckMesh.position.set(0, 0.05, 0);
  neck.add(neckMesh);

  const headMesh = new THREE.Mesh(new THREE.SphereGeometry(0.245, 24, 20), skinMat);
  headMesh.position.set(0, 0.195, 0);
  headMesh.scale.set(1.0, 1.03, 0.96);
  head.add(headMesh);

  for (const side of [-1, 1]) {
    const ear = new THREE.Mesh(new THREE.SphereGeometry(0.044, 12, 12), skinMat);
    ear.position.set(side * 0.235, 0.185, -0.01);
    ear.scale.set(0.55, 0.85, 0.7);
    head.add(ear);
  }

  // Expressive cartoon eyes + dark pupils + glossy shine
  const leftEye = new THREE.Group();
  leftEye.position.set(-0.082, 0.21, 0.215);
  const rightEye = new THREE.Group();
  rightEye.position.set(0.082, 0.21, 0.215);
  for (const eyeGroup of [leftEye, rightEye]) {
    const sclera = new THREE.Mesh(new THREE.SphereGeometry(0.046, 14, 14), eyeWhiteMat);
    sclera.scale.set(0.95, 1.15, 0.42);
    eyeGroup.add(sclera);

    const pupil = new THREE.Mesh(new THREE.SphereGeometry(0.022, 12, 12), pupilMat);
    pupil.position.set(0, 0, 0.018);
    pupil.scale.set(1, 1.12, 0.45);
    eyeGroup.add(pupil);

    const shine = new THREE.Mesh(new THREE.SphereGeometry(0.008, 8, 8), eyeWhiteMat);
    shine.position.set(0.008, 0.011, 0.026);
    eyeGroup.add(shine);
    head.add(eyeGroup);
  }

  // Curved eyebrows
  const leftBrow = new THREE.Mesh(new THREE.CapsuleGeometry(0.013, 0.068, 6, 10), browMat);
  leftBrow.position.set(-0.086, 0.278, 0.22);
  leftBrow.rotation.z = Math.PI / 2 + 0.08;
  head.add(leftBrow);

  const rightBrow = new THREE.Mesh(new THREE.CapsuleGeometry(0.013, 0.068, 6, 10), browMat);
  rightBrow.position.set(0.086, 0.278, 0.22);
  rightBrow.rotation.z = Math.PI / 2 - 0.08;
  head.add(rightBrow);

  // Soft rounded nose & small mouth
  const nose = new THREE.Mesh(new THREE.SphereGeometry(0.025, 10, 10), skinMat);
  nose.position.set(0, 0.168, 0.242);
  nose.scale.set(1.0, 0.85, 0.85);
  head.add(nose);

  const mouth = new THREE.Mesh(new THREE.CapsuleGeometry(0.01, 0.028, 6, 8), browMat);
  mouth.position.set(0, 0.098, 0.232);
  mouth.rotation.z = Math.PI / 2;
  head.add(mouth);

  // Subtle chin stubble
  for (let i = -1.5; i <= 1.5; i += 1) {
    const stubble = new THREE.Mesh(new THREE.CapsuleGeometry(0.003, 0.014, 4, 6), browMat);
    stubble.position.set(i * 0.012, 0.02, 0.205);
    head.add(stubble);
  }

  // --- Soft Puffy Curly Afro ---
  const afroPuffs: [number, number, number, number][] = [
    [0, 0.42, 0.0, 0.215],
    [-0.145, 0.385, 0.055, 0.15],
    [0.145, 0.385, 0.055, 0.15],
    [-0.185, 0.315, -0.055, 0.14],
    [0.185, 0.315, -0.055, 0.14],
    [0, 0.365, -0.145, 0.18],
    [-0.105, 0.45, -0.075, 0.15],
    [0.105, 0.45, -0.075, 0.15],
    [0, 0.405, 0.125, 0.145],
    [0, 0.25, -0.22, 0.13],
    [-0.13, 0.23, -0.175, 0.105],
    [0.13, 0.23, -0.175, 0.105],
  ];
  for (const [x, y, z, r] of afroPuffs) {
    const puff = new THREE.Mesh(new THREE.SphereGeometry(r, 16, 14), hairMat);
    puff.position.set(x, y, z);
    head.add(puff);
  }

  // --- Sleek Over-Ear Headphones ---
  const headband = new THREE.Mesh(new THREE.TorusGeometry(0.255, 0.02, 10, 28, Math.PI), hpBodyMat);
  headband.position.set(0, 0.22, 0.0);
  head.add(headband);

  for (const side of [-1, 1]) {
    const cup = new THREE.Mesh(new THREE.SphereGeometry(0.08, 16, 14), hpBodyMat);
    cup.position.set(side * 0.255, 0.19, 0.0);
    cup.scale.set(0.48, 1.0, 0.92);
    head.add(cup);

    const pad = new THREE.Mesh(new THREE.TorusGeometry(0.068, 0.02, 10, 20), hpPadMat);
    pad.position.set(side * 0.235, 0.19, 0.0);
    pad.rotation.y = Math.PI / 2;
    head.add(pad);
  }

  // --- Smooth Capsule Arms (Black Hoodie Sleeves + White Stripes) ---
  function buildArm(side: -1 | 1) {
    const shoulder = new THREE.Bone();
    shoulder.position.set(side * 0.165, 0.145, 0);
    chest.add(shoulder);

    // Smooth shoulder cap blended into the torso
    const shoulderCap = new THREE.Mesh(new THREE.SphereGeometry(0.082, 14, 12), hoodieMat);
    shoulderCap.scale.set(0.95, 0.9, 0.9);
    shoulder.add(shoulderCap);

    const upperArm = new THREE.Bone();
    upperArm.position.set(side * 0.025, 0, 0);
    shoulder.add(upperArm);

    const upperMesh = new THREE.Mesh(new THREE.CapsuleGeometry(0.066, 0.08, 10, 14), hoodieMat);
    upperMesh.position.set(0, -0.095, 0);
    upperArm.add(upperMesh);

    const upperStripe = new THREE.Mesh(new THREE.CapsuleGeometry(0.0085, 0.11, 6, 8), stripeMat);
    upperStripe.position.set(side * 0.062, -0.095, 0);
    upperArm.add(upperStripe);

    const lowerArm = new THREE.Bone();
    lowerArm.position.set(0, -0.19, 0);
    upperArm.add(lowerArm);

    // Smooth elbow joint sphere so bent arms have no gap
    const elbowCap = new THREE.Mesh(new THREE.SphereGeometry(0.066, 12, 10), hoodieMat);
    lowerArm.add(elbowCap);

    const lowerMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.066, 0.076, 0.14, 14), hoodieMat);
    lowerMesh.position.set(0, -0.08, 0);
    lowerArm.add(lowerMesh);

    const lowerStripe = new THREE.Mesh(new THREE.CapsuleGeometry(0.0085, 0.11, 6, 8), stripeMat);
    lowerStripe.position.set(side * 0.069, -0.08, 0);
    lowerStripe.rotation.z = side * 0.06;
    lowerArm.add(lowerStripe);

    const cuff = new THREE.Mesh(new THREE.TorusGeometry(0.048, 0.02, 8, 16), cuffMat);
    cuff.position.set(0, -0.16, 0);
    cuff.rotation.x = Math.PI / 2;
    lowerArm.add(cuff);

    const hand = new THREE.Bone();
    hand.position.set(0, -0.185, 0);
    lowerArm.add(hand);

    const palm = new THREE.Mesh(new THREE.SphereGeometry(0.046, 12, 12), skinMat);
    palm.position.set(0, -0.038, 0);
    palm.scale.set(0.95, 1.05, 0.68);
    hand.add(palm);

    const thumb = new THREE.Mesh(new THREE.CapsuleGeometry(0.013, 0.032, 6, 8), palmMat);
    thumb.position.set(-side * 0.044, -0.028, 0.015);
    thumb.rotation.z = -side * 0.52;
    hand.add(thumb);

    for (let f = -1; f <= 1; f++) {
      const finger = new THREE.Mesh(new THREE.CapsuleGeometry(0.011, 0.034, 6, 8), skinMat);
      finger.position.set(f * 0.024, -0.082, 0);
      finger.rotation.z = f * 0.1;
      hand.add(finger);

      const nail = new THREE.Mesh(new THREE.SphereGeometry(0.008, 6, 6), nailMat);
      nail.position.set(f * 0.024, -0.102, 0.007);
      nail.scale.set(1, 0.9, 0.5);
      hand.add(nail);
    }

    const socket = new THREE.Object3D();
    socket.position.set(0, -0.05, 0.045);
    hand.add(socket);

    return { shoulder, upperArm, lowerArm, hand, socket };
  }

  const rightArm = buildArm(-1);
  const leftArm = buildArm(1);

  // --- Smooth Capsule Legs (Full Leg IK Ready!) & Sneakers ---
  function buildLeg(side: -1 | 1) {
    const upperLeg = new THREE.Bone();
    upperLeg.position.set(side * 0.105, -0.04, 0);
    hips.add(upperLeg);

    const shortLeg = new THREE.Mesh(new THREE.CylinderGeometry(0.076, 0.09, 0.135, 16), shortsMat);
    shortLeg.position.set(0, -0.045, 0);
    upperLeg.add(shortLeg);

    const thighSkin = new THREE.Mesh(new THREE.CapsuleGeometry(0.025, 0.18, 8, 12), skinMat);
    thighSkin.position.set(0, -0.185, 0);
    upperLeg.add(thighSkin);

    const lowerLeg = new THREE.Bone();
    lowerLeg.position.set(0, -0.29, 0);
    upperLeg.add(lowerLeg);

    const shinMesh = new THREE.Mesh(new THREE.CapsuleGeometry(0.023, 0.27, 8, 12), skinMat);
    shinMesh.position.set(0, -0.14, 0);
    lowerLeg.add(shinMesh);

    const foot = new THREE.Bone();
    foot.position.set(0, -0.29, 0.015);
    lowerLeg.add(foot);

    const shoeUpper = new THREE.Mesh(new THREE.CapsuleGeometry(0.048, 0.09, 8, 14), shoeMat);
    shoeUpper.rotation.x = Math.PI / 2;
    shoeUpper.scale.set(1.05, 1, 0.78);
    shoeUpper.position.set(0, -0.035, 0.045);
    foot.add(shoeUpper);

    const sole = new THREE.Mesh(new THREE.CapsuleGeometry(0.052, 0.098, 8, 14), soleMat);
    sole.rotation.x = Math.PI / 2;
    sole.scale.set(1.05, 1, 0.36);
    sole.position.set(0, -0.075, 0.045);
    foot.add(sole);

    return { upperLeg, lowerLeg, foot };
  }

  const leftLeg = buildLeg(-1);
  const rightLeg = buildLeg(1);

  const chestSocket = new THREE.Object3D();
  chestSocket.position.set(0, 0.02, 0.32);
  chest.add(chestSocket);

  const headSocket = new THREE.Object3D();
  headSocket.position.set(0, 0.22, 0);
  head.add(headSocket);

  const headTopAnchor = new THREE.Object3D();
  headTopAnchor.position.set(0, 0.64, 0);
  head.add(headTopAnchor);

  const bones: MascotBones = {
    hips,
    spine,
    chest,
    neck,
    head,
    leftShoulder: leftArm.shoulder,
    leftUpperArm: leftArm.upperArm,
    leftLowerArm: leftArm.lowerArm,
    leftHand: leftArm.hand,
    rightShoulder: rightArm.shoulder,
    rightUpperArm: rightArm.upperArm,
    rightLowerArm: rightArm.lowerArm,
    rightHand: rightArm.hand,
    leftUpperLeg: leftLeg.upperLeg,
    leftLowerLeg: leftLeg.lowerLeg,
    leftFoot: leftLeg.foot,
    rightUpperLeg: rightLeg.upperLeg,
    rightLowerLeg: rightLeg.lowerLeg,
    rightFoot: rightLeg.foot,
    braids: [],
    bag: bagBone,
  };

  const anatomy: RigAnatomy = {
    chestFrontZ: 0.19,
    faceFrontZ: 0.24,
    mouthY: 1.41,
    eyeY: 1.52,
    headHalfWidth: 0.24,
    crownY: 1.95,
    armLen: 0.38,
    legLen: 0.56,
    hipWidth: 0.2,
    shoulderWidth: 0.46,
    hasEyeBones: true,
  };

  root.updateMatrixWorld(true);
  root.traverse((obj) => recordRest(obj, restPoses));

  const dispose = () => {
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
    face: { leftEye, rightEye, leftBrow, rightBrow, mouth },
    restPoses,
    rightHandSocket: rightArm.socket,
    leftHandSocket: leftArm.socket,
    chestSocket,
    headSocket,
    headTopAnchor,
    hipsPosScale: 1,
    anatomy,
    profile,
    isExternalGlb: false,
    dispose,
  };
}

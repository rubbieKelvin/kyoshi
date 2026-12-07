import * as THREE from "three";
import type { BoneRest, MascotBones, MascotRig } from "./rig";

const PALETTE = {
  skin: 0xd94f34,
  skinHighlight: 0xed7757,
  beanie: 0x6b7042,
  beanieCuff: 0x565b33,
  beaniePatch: 0x9e9d63,
  braidDark: 0x351a3c,
  braidPurple: 0x5c348a,
  eye: 0x1d1115,
  eyeShine: 0xffffff,
  brow: 0x451c52,
  hoodie: 0xf2e5d7,
  hoodieAccent: 0xe69f8c,
  hoodieShadow: 0xd8c6b4,
  bag: 0x6f7544,
  bagStrap: 0x5d6338,
  shorts: 0x9c8876,
  sneakerMain: 0xefe3d5,
  sneakerTrim: 0xc2a68d,
  sneakerSole: 0x6d7243,
  bracelet: 0x62468e,
  outline: 0x2b1418,
};

function createToonGradient(): THREE.DataTexture {
  const colors = new Uint8Array([145, 205, 255]);
  const tex = new THREE.DataTexture(colors, 3, 1, THREE.RedFormat);
  tex.minFilter = THREE.NearestFilter;
  tex.magFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  tex.needsUpdate = true;
  return tex;
}

function toonMat(color: number, gradient: THREE.DataTexture): THREE.MeshToonMaterial {
  return new THREE.MeshToonMaterial({ color, gradientMap: gradient });
}

function addOutline(mesh: THREE.Mesh, thickness = 1.055): void {
  const outlineMat = new THREE.MeshBasicMaterial({
    color: PALETTE.outline,
    side: THREE.BackSide,
  });
  const outline = new THREE.Mesh(mesh.geometry, outlineMat);
  outline.scale.setScalar(thickness);
  outline.renderOrder = -1;
  mesh.add(outline);
}

function createRoundedBox(w: number, h: number, d: number): THREE.BoxGeometry {
  return new THREE.BoxGeometry(w, h, d, 2, 2, 2);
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

export function createProceduralCharacter(): MascotRig {
  const root = new THREE.Group();
  const gradient = createToonGradient();
  const restPoses = new Map<THREE.Object3D, BoneRest>();

  const skinMat = toonMat(PALETTE.skin, gradient);
  const skinHiMat = toonMat(PALETTE.skinHighlight, gradient);
  const beanieMat = toonMat(PALETTE.beanie, gradient);
  const beanieCuffMat = toonMat(PALETTE.beanieCuff, gradient);
  const patchMat = toonMat(PALETTE.beaniePatch, gradient);
  const braidDarkMat = toonMat(PALETTE.braidDark, gradient);
  const braidPurpleMat = toonMat(PALETTE.braidPurple, gradient);
  const eyeMat = new THREE.MeshBasicMaterial({ color: PALETTE.eye });
  const shineMat = new THREE.MeshBasicMaterial({ color: PALETTE.eyeShine });
  const browMat = toonMat(PALETTE.brow, gradient);
  const hoodieMat = toonMat(PALETTE.hoodie, gradient);
  const hoodieAccentMat = toonMat(PALETTE.hoodieAccent, gradient);
  const hoodieShadowMat = toonMat(PALETTE.hoodieShadow, gradient);
  const bagMat = toonMat(PALETTE.bag, gradient);
  const strapMat = toonMat(PALETTE.bagStrap, gradient);
  const shortsMat = toonMat(PALETTE.shorts, gradient);
  const sneakerMat = toonMat(PALETTE.sneakerMain, gradient);
  const sneakerTrimMat = toonMat(PALETTE.sneakerTrim, gradient);
  const soleMat = toonMat(PALETTE.sneakerSole, gradient);
  const braceletMat = toonMat(PALETTE.bracelet, gradient);

  // Bone hierarchy (centered at y = 0 at feet)
  const hips = new THREE.Bone();
  hips.position.set(0, 0.72, 0);
  root.add(hips);

  const spine = new THREE.Bone();
  spine.position.set(0, 0.08, 0);
  hips.add(spine);

  const chest = new THREE.Bone();
  chest.position.set(0, 0.24, 0);
  spine.add(chest);

  const neck = new THREE.Bone();
  neck.position.set(0, 0.22, 0);
  chest.add(neck);

  const head = new THREE.Bone();
  head.position.set(0, 0.12, 0);
  neck.add(head);

  // --- Pelvis / Shorts ---
  const shortsGroup = new THREE.Group();
  const pelvisMesh = new THREE.Mesh(createRoundedBox(0.42, 0.16, 0.28), shortsMat);
  pelvisMesh.position.set(0, -0.02, 0);
  addOutline(pelvisMesh, 1.06);
  shortsGroup.add(pelvisMesh);
  hips.add(shortsGroup);

  // --- Torso / Oversized Hoodie ---
  const torsoMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.22, 0.25, 0.42, 12), hoodieMat);
  torsoMesh.position.set(0, 0.12, 0);
  torsoMesh.scale.set(1.05, 1, 0.78);
  addOutline(torsoMesh, 1.05);
  spine.add(torsoMesh);

  // Hoodie chest stripe & hem
  const chestStripe = new THREE.Mesh(createRoundedBox(0.24, 0.1, 0.04), hoodieAccentMat);
  chestStripe.position.set(0, 0.02, 0.17);
  chest.add(chestStripe);

  const hoodieHem = new THREE.Mesh(new THREE.CylinderGeometry(0.26, 0.26, 0.07, 12), hoodieShadowMat);
  hoodieHem.position.set(0, -0.07, 0);
  hoodieHem.scale.set(1.05, 1, 0.78);
  spine.add(hoodieHem);

  // Crossbody olive sling bag
  const bagBone = new THREE.Bone();
  chest.add(bagBone);
  const strap = new THREE.Mesh(createRoundedBox(0.09, 0.52, 0.34), strapMat);
  strap.position.set(0.0, -0.05, 0.0);
  strap.rotation.z = -0.68;
  bagBone.add(strap);

  const pouch = new THREE.Mesh(createRoundedBox(0.16, 0.2, 0.1), bagMat);
  pouch.position.set(-0.08, -0.06, 0.19);
  pouch.rotation.z = -0.58;
  addOutline(pouch, 1.08);
  bagBone.add(pouch);

  // --- Neck & Head ---
  const neckMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.075, 0.09, 0.12, 10), skinMat);
  neckMesh.position.set(0, 0.05, 0);
  neck.add(neckMesh);

  const headMesh = new THREE.Mesh(new THREE.SphereGeometry(0.29, 18, 16), skinMat);
  headMesh.position.set(0, 0.19, 0);
  headMesh.scale.set(1.06, 0.96, 0.96);
  addOutline(headMesh, 1.045);
  head.add(headMesh);

  // Nose/cheek band-aid highlight
  const cheekPatch = new THREE.Mesh(createRoundedBox(0.06, 0.03, 0.02), skinHiMat);
  cheekPatch.position.set(-0.07, 0.16, 0.27);
  cheekPatch.rotation.z = -0.35;
  head.add(cheekPatch);

  // Ears
  for (const side of [-1, 1]) {
    const ear = new THREE.Mesh(new THREE.SphereGeometry(0.06, 10, 10), skinMat);
    ear.position.set(side * 0.29, 0.17, -0.01);
    ear.scale.set(0.55, 0.9, 0.7);
    addOutline(ear, 1.08);
    head.add(ear);
  }

  // Eyes (oversized dark eyes + specular shine)
  const leftEye = new THREE.Group();
  leftEye.position.set(-0.115, 0.18, 0.255);
  const rightEye = new THREE.Group();
  rightEye.position.set(0.115, 0.18, 0.255);
  for (const eyeGroup of [leftEye, rightEye]) {
    const orb = new THREE.Mesh(new THREE.SphereGeometry(0.052, 12, 12), eyeMat);
    orb.scale.set(1.0, 1.15, 0.5);
    eyeGroup.add(orb);
    const shine = new THREE.Mesh(new THREE.SphereGeometry(0.014, 8, 8), shineMat);
    shine.position.set(0.016, 0.022, 0.025);
    eyeGroup.add(shine);
    head.add(eyeGroup);
  }

  // Thick purple eyebrows
  const leftBrow = new THREE.Mesh(createRoundedBox(0.11, 0.038, 0.04), browMat);
  leftBrow.position.set(-0.12, 0.265, 0.265);
  leftBrow.rotation.z = -0.14;
  head.add(leftBrow);

  const rightBrow = new THREE.Mesh(createRoundedBox(0.11, 0.038, 0.04), browMat);
  rightBrow.position.set(0.12, 0.265, 0.265);
  rightBrow.rotation.z = 0.14;
  head.add(rightBrow);

  // Expressive mouth
  const mouth = new THREE.Mesh(createRoundedBox(0.08, 0.024, 0.02), browMat);
  mouth.position.set(0, 0.085, 0.27);
  head.add(mouth);

  // Olive beanie + cuff + patch
  const beanieDome = new THREE.Mesh(
    new THREE.SphereGeometry(0.305, 18, 12, 0, Math.PI * 2, 0, Math.PI * 0.58),
    beanieMat,
  );
  beanieDome.position.set(0, 0.26, -0.01);
  beanieDome.rotation.x = -0.14;
  addOutline(beanieDome, 1.045);
  head.add(beanieDome);

  const beanieCuff = new THREE.Mesh(new THREE.TorusGeometry(0.285, 0.058, 10, 22), beanieCuffMat);
  beanieCuff.position.set(0, 0.275, -0.01);
  beanieCuff.rotation.x = Math.PI / 2 - 0.14;
  beanieCuff.scale.set(1.06, 0.98, 1.05);
  addOutline(beanieCuff, 1.05);
  head.add(beanieCuff);

  const beaniePatch = new THREE.Mesh(createRoundedBox(0.055, 0.055, 0.025), patchMat);
  beaniePatch.position.set(0, 0.34, 0.295);
  beaniePatch.rotation.x = -0.25;
  head.add(beaniePatch);

  // Dreads / Braids with secondary-motion swing bones
  const braids: THREE.Bone[] = [];
  const braidSpecs = [
    { x: -0.27, y: 0.24, z: 0.09, len: 0.24, mat: braidDarkMat, rz: -0.18 },
    { x: -0.29, y: 0.23, z: -0.02, len: 0.28, mat: braidPurpleMat, rz: -0.22 },
    { x: -0.24, y: 0.24, z: -0.15, len: 0.26, mat: braidDarkMat, rz: -0.15 },
    { x: 0.27, y: 0.24, z: 0.09, len: 0.24, mat: braidPurpleMat, rz: 0.18 },
    { x: 0.29, y: 0.23, z: -0.02, len: 0.28, mat: braidDarkMat, rz: 0.22 },
    { x: 0.24, y: 0.24, z: -0.15, len: 0.26, mat: braidPurpleMat, rz: 0.15 },
    { x: -0.11, y: 0.25, z: -0.24, len: 0.25, mat: braidDarkMat, rz: -0.06 },
    { x: 0.11, y: 0.25, z: -0.24, len: 0.25, mat: braidPurpleMat, rz: 0.06 },
  ];
  for (const spec of braidSpecs) {
    const bone = new THREE.Bone();
    bone.position.set(spec.x, spec.y, spec.z);
    bone.rotation.z = spec.rz;
    const strand = new THREE.Mesh(new THREE.CylinderGeometry(0.036, 0.044, spec.len, 8), spec.mat);
    strand.position.set(0, -spec.len / 2, 0);
    addOutline(strand, 1.09);
    bone.add(strand);
    head.add(bone);
    braids.push(bone);
  }

  // --- Arms ---
  function buildArm(side: -1 | 1) {
    const shoulder = new THREE.Bone();
    shoulder.position.set(side * 0.24, 0.16, 0);
    chest.add(shoulder);

    const upperArm = new THREE.Bone();
    upperArm.position.set(side * 0.04, 0, 0);
    shoulder.add(upperArm);

    const upperMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.078, 0.088, 0.22, 10), hoodieMat);
    upperMesh.position.set(0, -0.1, 0);
    addOutline(upperMesh, 1.07);
    upperArm.add(upperMesh);

    if (side === 1) {
      const armPatch = new THREE.Mesh(createRoundedBox(0.08, 0.07, 0.08), hoodieAccentMat);
      armPatch.position.set(0.03, -0.08, 0);
      upperArm.add(armPatch);
    }

    const lowerArm = new THREE.Bone();
    lowerArm.position.set(0, -0.2, 0);
    upperArm.add(lowerArm);

    const lowerMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.082, 0.068, 0.18, 10), hoodieMat);
    lowerMesh.position.set(0, -0.08, 0);
    addOutline(lowerMesh, 1.07);
    lowerArm.add(lowerMesh);

    const cuff = new THREE.Mesh(new THREE.CylinderGeometry(0.072, 0.072, 0.04, 10), hoodieShadowMat);
    cuff.position.set(0, -0.17, 0);
    lowerArm.add(cuff);

    const hand = new THREE.Bone();
    hand.position.set(0, -0.19, 0);
    lowerArm.add(hand);

    if (side === -1) {
      const bracelet = new THREE.Mesh(new THREE.TorusGeometry(0.058, 0.015, 6, 12), braceletMat);
      bracelet.rotation.x = Math.PI / 2;
      bracelet.position.set(0, 0.01, 0);
      hand.add(bracelet);
    }

    const palm = new THREE.Mesh(createRoundedBox(0.095, 0.095, 0.065), skinMat);
    palm.position.set(0, -0.045, 0);
    addOutline(palm, 1.09);
    hand.add(palm);

    // Stylized chunky thumb + fingers
    const thumb = new THREE.Mesh(createRoundedBox(0.035, 0.06, 0.035), skinMat);
    thumb.position.set(-side * 0.055, -0.03, 0.02);
    thumb.rotation.z = -side * 0.55;
    hand.add(thumb);

    for (let f = -1; f <= 1; f++) {
      const finger = new THREE.Mesh(createRoundedBox(0.026, 0.065, 0.03), skinHiMat);
      finger.position.set(f * 0.032, -0.105, 0);
      finger.rotation.z = f * 0.15;
      hand.add(finger);
    }

    const socket = new THREE.Object3D();
    socket.position.set(0, -0.06, 0.05);
    hand.add(socket);

    return { shoulder, upperArm, lowerArm, hand, socket };
  }

  const rightArm = buildArm(-1);
  const leftArm = buildArm(1);

  // --- Legs & Chunky Sneakers ---
  function buildLeg(side: -1 | 1) {
    const upperLeg = new THREE.Bone();
    upperLeg.position.set(side * 0.125, -0.06, 0);
    hips.add(upperLeg);

    const shortLeg = new THREE.Mesh(new THREE.CylinderGeometry(0.088, 0.092, 0.15, 10), shortsMat);
    shortLeg.position.set(0, -0.06, 0);
    addOutline(shortLeg, 1.07);
    upperLeg.add(shortLeg);

    const thighSkin = new THREE.Mesh(new THREE.CylinderGeometry(0.06, 0.055, 0.16, 10), skinMat);
    thighSkin.position.set(0, -0.18, 0);
    addOutline(thighSkin, 1.08);
    upperLeg.add(thighSkin);

    const lowerLeg = new THREE.Bone();
    lowerLeg.position.set(0, -0.25, 0);
    upperLeg.add(lowerLeg);

    const shinMesh = new THREE.Mesh(new THREE.CylinderGeometry(0.054, 0.048, 0.15, 10), skinMat);
    shinMesh.position.set(0, -0.07, 0);
    addOutline(shinMesh, 1.08);
    lowerLeg.add(shinMesh);

    const sock = new THREE.Mesh(new THREE.CylinderGeometry(0.062, 0.06, 0.14, 10), sneakerMat);
    sock.position.set(0, -0.18, 0);
    addOutline(sock, 1.07);
    lowerLeg.add(sock);

    const foot = new THREE.Bone();
    foot.position.set(0, -0.25, 0.02);
    lowerLeg.add(foot);

    // Chunky sneaker
    const shoeUpper = new THREE.Mesh(createRoundedBox(0.16, 0.12, 0.28), sneakerMat);
    shoeUpper.position.set(0, -0.05, 0.05);
    addOutline(shoeUpper, 1.06);
    foot.add(shoeUpper);

    const toeCap = new THREE.Mesh(createRoundedBox(0.155, 0.075, 0.11), sneakerTrimMat);
    toeCap.position.set(0, -0.07, 0.15);
    foot.add(toeCap);

    const tongue = new THREE.Mesh(createRoundedBox(0.11, 0.09, 0.06), sneakerMat);
    tongue.position.set(0, 0.01, 0.07);
    tongue.rotation.x = -0.35;
    foot.add(tongue);

    const sole = new THREE.Mesh(createRoundedBox(0.175, 0.048, 0.3), soleMat);
    sole.position.set(0, -0.12, 0.05);
    addOutline(sole, 1.06);
    foot.add(sole);

    return { upperLeg, lowerLeg, foot };
  }

  const leftLeg = buildLeg(-1);
  const rightLeg = buildLeg(1);

  // Helper sockets
  const chestSocket = new THREE.Object3D();
  chestSocket.position.set(0, 0.02, 0.34);
  chest.add(chestSocket);

  const headSocket = new THREE.Object3D();
  headSocket.position.set(0, 0.25, 0);
  head.add(headSocket);

  const headTopAnchor = new THREE.Object3D();
  headTopAnchor.position.set(0, 0.68, 0);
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
    braids,
    bag: bagBone,
  };

  root.updateMatrixWorld(true);
  root.traverse((obj) => recordRest(obj, restPoses));

  const dispose = () => {
    gradient.dispose();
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
    isExternalGlb: false,
    dispose,
  };
}

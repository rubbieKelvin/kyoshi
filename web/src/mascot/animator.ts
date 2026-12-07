import * as THREE from "three";
import type { MascotAction, MascotMood, MascotProp } from "../shared/types";
import type { MascotRig } from "./rig";

const ACTION_DURATIONS: Record<MascotAction, number> = {
  jump: 1.0,
  wave: 1.8,
  dance: 2.4,
  spin: 1.1,
  sleep: Infinity,
  nod: 1.1,
  laugh: 1.7,
  think: 2.0,
  surprised: 1.3,
  celebrate: 2.1,
  type: 2.4,
  brush_hair: 2.2,
  drink: 2.1,
  read: 2.4,
  inspect: 2.2,
  chill: 2.4,
};

const tmpEuler = new THREE.Euler();
const tmpQuat = new THREE.Quaternion();
const tmpParentInv = new THREE.Quaternion();

export class MascotAnimator {
  private mood: MascotMood = "neutral";
  private prop: MascotProp = "none";
  private activeAction: MascotAction | null = null;
  private actionElapsed = 0;
  private isSpeaking = false;
  private nextBlink = 2.6;
  private blinkTimer = 0;
  private elapsed = 0;
  private queue: MascotAction[] = [];

  constructor(private rig: MascotRig) {}

  setMood(mood: MascotMood): void {
    this.mood = mood;
  }

  setProp(prop: MascotProp): void {
    this.prop = prop;
  }

  setSpeaking(speaking: boolean): void {
    this.isSpeaking = speaking;
  }

  play(action: MascotAction): void {
    if (this.activeAction === null || this.activeAction === "sleep") {
      this.activeAction = action;
      this.actionElapsed = 0;
      return;
    }
    if (this.queue.length < 3) {
      this.queue.push(action);
    }
  }

  private rotateBone(bone: THREE.Object3D | undefined, rx: number, ry: number, rz: number, blend: number): void {
    if (!bone) return;
    const rest = this.rig.restPoses.get(bone);
    if (!rest) return;
    tmpEuler.set(rx, ry, rz, "XYZ");
    tmpQuat.setFromEuler(tmpEuler);
    tmpQuat.multiply(rest.worldQuat);
    tmpParentInv.copy(rest.parentWorldQuat).invert();
    tmpQuat.premultiply(tmpParentInv);
    bone.quaternion.slerp(tmpQuat, blend);
  }

  private offsetPos(bone: THREE.Object3D | undefined, dx: number, dy: number, dz: number, blend: number): void {
    if (!bone) return;
    const rest = this.rig.restPoses.get(bone);
    if (!rest) return;
    const s = bone === this.rig.root ? 1 : 1 / (this.rig.hipsPosScale || 1);
    bone.position.lerp(new THREE.Vector3(rest.pos.x + dx * s, rest.pos.y + dy * s, rest.pos.z + dz * s), blend);
  }

  update(dt: number): void {
    this.elapsed += dt;
    this.rig.mixer?.update(dt);

    if (this.activeAction !== null) {
      this.actionElapsed += dt;
      const dur = ACTION_DURATIONS[this.activeAction];
      if (this.actionElapsed >= dur) {
        this.activeAction = this.queue.shift() ?? null;
        this.actionElapsed = 0;
      }
    }

    const blend = Math.min(1, dt * 10);
    const t = this.elapsed;
    const b = this.rig.bones;

    // Base idle life
    const energy = this.mood === "hyped" || this.mood === "excited" ? 1.45 : this.mood === "sleepy" ? 0.5 : 1.0;
    const breath = Math.sin(t * 2.2 * energy);
    const sway = Math.sin(t * 1.1 * energy);

    let rootY = 0;
    let rootRotY = 0;
    let hipsPos = [sway * 0.015, breath * 0.012, 0];
    let hipsRot = [0, sway * 0.04, sway * 0.025];
    let spineRot = [breath * 0.03, 0, 0];
    let chestRot = [breath * 0.04, 0, 0];
    let headRot = [Math.sin(t * 0.9) * 0.04, Math.sin(t * 0.55) * 0.09, Math.sin(t * 0.7) * 0.03];
    let lUpperArm = [0.05, 0, -0.22 - breath * 0.03];
    let lLowerArm = [-0.28, 0, -0.08];
    let rUpperArm = [0.05, 0, 0.22 + breath * 0.03];
    let rLowerArm = [-0.28, 0, 0.08];
    let lUpperLeg = [0, 0, 0.04];
    let lLowerLeg = [0, 0, 0];
    let rUpperLeg = [0, 0, -0.04];
    let rLowerLeg = [0, 0, 0];

    // Mood baseline adjustments
    if (this.mood === "happy" || this.mood === "playful") {
      hipsPos[1] += Math.abs(Math.sin(t * 3.2)) * 0.015;
    } else if (this.mood === "curious") {
      headRot[2] += 0.16;
      headRot[0] -= 0.06;
    } else if (this.mood === "focused") {
      spineRot[0] += 0.08;
      headRot[0] += 0.08;
    } else if (this.mood === "sleepy") {
      headRot[0] += 0.14 + Math.sin(t * 0.8) * 0.05;
      spineRot[0] += 0.08;
    }

    // Subtle speaking gesture
    if (this.isSpeaking) {
      headRot[0] += Math.sin(t * 9) * 0.04;
      headRot[2] += Math.sin(t * 4.5) * 0.05;
      lUpperArm[0] -= 0.15 + Math.sin(t * 5) * 0.08;
      lLowerArm[0] -= 0.35;
    }

    // Prop-holding posture when idle
    if (this.activeAction === null && this.prop !== "none") {
      if (this.prop === "laptop" || this.prop === "gamepad") {
        lUpperArm = [-0.55, -0.25, -0.18];
        lLowerArm = [-0.75, 0, -0.25];
        rUpperArm = [-0.55, 0.25, 0.18];
        rLowerArm = [-0.75, 0, 0.25];
        headRot[0] += 0.12;
      } else if (this.prop === "book") {
        lUpperArm = [-0.6, -0.22, -0.12];
        lLowerArm = [-0.65, 0, -0.2];
        rUpperArm = [-0.6, 0.22, 0.12];
        rLowerArm = [-0.65, 0, 0.2];
        headRot[0] += 0.18;
      } else if (this.prop === "water_bottle" || this.prop === "coffee" || this.prop === "comb" || this.prop === "magnifying_glass") {
        rUpperArm = [-0.45, 0.1, 0.28];
        rLowerArm = [-0.72, 0, 0.1];
      }
    }

    // Active action overrides
    const a = this.activeAction;
    const ae = this.actionElapsed;
    if (a === "jump") {
      const p = ae / ACTION_DURATIONS.jump;
      const arc = Math.sin(p * Math.PI);
      rootY = arc * 0.42;
      lUpperArm = [-0.5 * arc, 0, -0.22 - 1.1 * arc];
      rUpperArm = [-0.5 * arc, 0, 0.22 + 1.1 * arc];
      lUpperLeg = [-0.4 * arc, 0, -0.05];
      lLowerLeg = [0.7 * arc, 0, 0];
      rUpperLeg = [-0.4 * arc, 0, 0.05];
      rLowerLeg = [0.7 * arc, 0, 0];
    } else if (a === "wave") {
      const w = Math.sin(ae * 10);
      rUpperArm = [-0.35, -0.2, -2.1 + w * 0.25];
      rLowerArm = [-0.45, 0, -0.4 + w * 0.35];
      headRot[2] = -0.14;
    } else if (a === "dance") {
      const beat = Math.sin(ae * 8);
      const step = Math.cos(ae * 4);
      hipsPos[0] = step * 0.08;
      hipsPos[1] = Math.abs(beat) * 0.06;
      hipsRot[2] = step * 0.14;
      chestRot[1] = -step * 0.22;
      lUpperArm = [-0.7 + beat * 0.4, -0.2, 0.7];
      lLowerArm = [-0.9, 0, -0.2];
      rUpperArm = [-0.7 - beat * 0.4, 0.2, -0.7];
      rLowerArm = [-0.9, 0, 0.2];
      headRot[2] = step * 0.15;
    } else if (a === "spin") {
      const p = ae / ACTION_DURATIONS.spin;
      rootRotY = p * Math.PI * 2;
      rootY = Math.sin(p * Math.PI) * 0.16;
      lUpperArm = [0, 0, 0.8];
      rUpperArm = [0, 0, -0.8];
    } else if (a === "sleep") {
      hipsPos[1] = -0.06 + Math.sin(t * 1.4) * 0.015;
      spineRot[0] = 0.24;
      headRot = [0.35 + Math.sin(t * 1.4) * 0.04, 0.08, 0.12];
      lUpperArm = [0.15, 0, -0.12];
      rUpperArm = [0.15, 0, 0.12];
    } else if (a === "nod") {
      headRot[0] = 0.25 * Math.abs(Math.sin(ae * 8));
    } else if (a === "laugh") {
      const ch = Math.sin(ae * 14);
      hipsPos[1] = Math.abs(ch) * 0.04;
      chestRot[0] = -0.16 + ch * 0.08;
      headRot[0] = -0.22 + ch * 0.1;
      lUpperArm = [-0.4, -0.3, -0.35];
      lLowerArm = [-0.9, 0, -0.3];
      rUpperArm = [-0.4, 0.3, 0.35];
      rLowerArm = [-0.9, 0, 0.3];
    } else if (a === "think") {
      headRot = [-0.08, 0.2, 0.18];
      rUpperArm = [-0.95, 0.3, -0.35];
      rLowerArm = [-1.45, 0, 0.3];
      lUpperArm = [-0.2, -0.2, -0.25];
      lLowerArm = [-0.7, 0, -0.4];
    } else if (a === "surprised") {
      const env = Math.sin((ae / ACTION_DURATIONS.surprised) * Math.PI);
      rootY = env * 0.12;
      chestRot[0] = -0.18 * env;
      headRot[0] = -0.15 * env;
      lUpperArm = [-0.8 * env, 0, 0.9 * env];
      rUpperArm = [-0.8 * env, 0, -0.9 * env];
    } else if (a === "celebrate") {
      const jump = Math.abs(Math.sin(ae * 6.5));
      rootY = jump * 0.2;
      lUpperArm = [-0.3, -0.2, 2.1 + Math.sin(ae * 10) * 0.2];
      rUpperArm = [-0.3, 0.2, -2.1 - Math.sin(ae * 10) * 0.2];
      headRot[0] = -0.12;
    } else if (a === "type") {
      const tapL = Math.sin(ae * 18) * 0.12;
      const tapR = Math.cos(ae * 18) * 0.12;
      spineRot[0] = 0.12;
      headRot[0] = 0.18;
      lUpperArm = [-0.65, -0.28, -0.15];
      lLowerArm = [-0.85 + tapL, 0, -0.22];
      rUpperArm = [-0.65, 0.28, 0.15];
      rLowerArm = [-0.85 + tapR, 0, 0.22];
    } else if (a === "brush_hair") {
      const stroke = Math.sin(ae * 6);
      headRot[2] = -0.18 + stroke * 0.08;
      rUpperArm = [-1.1, -0.15, -1.6 + stroke * 0.25];
      rLowerArm = [-1.15 - stroke * 0.35, 0, 0.2];
    } else if (a === "drink") {
      const sip = Math.sin(Math.min(1, ae / ACTION_DURATIONS.drink) * Math.PI);
      headRot[0] = -0.28 * sip;
      rUpperArm = [-1.1 * sip - 0.2, 0.25 * sip, 0.25];
      rLowerArm = [-1.25 * sip - 0.3, 0, -0.2 * sip];
    } else if (a === "read") {
      headRot[0] = 0.22 + Math.sin(ae * 2) * 0.04;
      headRot[1] = Math.sin(ae * 1.5) * 0.12;
      lUpperArm = [-0.65, -0.22, -0.15];
      lLowerArm = [-0.75, 0, -0.22];
      rUpperArm = [-0.65, 0.22, 0.15];
      rLowerArm = [-0.75, 0, 0.22];
    } else if (a === "inspect") {
      spineRot[0] = 0.2;
      headRot = [0.06, -0.15, 0.12];
      rUpperArm = [-1.05, 0.32, 0.2];
      rLowerArm = [-0.95, 0, -0.15];
    } else if (a === "chill") {
      hipsRot[2] = Math.sin(ae * 2) * 0.06;
      headRot[2] = Math.sin(ae * 1.6) * 0.1;
      lUpperArm = [0.1, 0, -0.28];
      rUpperArm = [-0.45, 0.15, 0.28];
      rLowerArm = [-0.85, 0, 0.1];
    }

    // Apply transforms
    this.offsetPos(this.rig.root, 0, rootY, 0, blend);
    this.rotateBone(this.rig.root, 0, rootRotY, 0, blend);
    this.offsetPos(b.hips, hipsPos[0], hipsPos[1], hipsPos[2], blend);
    this.rotateBone(b.hips, hipsRot[0], hipsRot[1], hipsRot[2], blend);
    this.rotateBone(b.spine, spineRot[0], spineRot[1], spineRot[2], blend);
    this.rotateBone(b.chest, chestRot[0], chestRot[1], chestRot[2], blend);
    this.rotateBone(b.head, headRot[0], headRot[1], headRot[2], blend);

    this.rotateBone(b.leftUpperArm, lUpperArm[0], lUpperArm[1], lUpperArm[2], blend);
    this.rotateBone(b.leftLowerArm, lLowerArm[0], lLowerArm[1], lLowerArm[2], blend);
    this.rotateBone(b.rightUpperArm, rUpperArm[0], rUpperArm[1], rUpperArm[2], blend);
    this.rotateBone(b.rightLowerArm, rLowerArm[0], rLowerArm[1], rLowerArm[2], blend);

    this.rotateBone(b.leftUpperLeg, lUpperLeg[0], lUpperLeg[1], lUpperLeg[2], blend);
    this.rotateBone(b.leftLowerLeg, lLowerLeg[0], lLowerLeg[1], lLowerLeg[2], blend);
    this.rotateBone(b.rightUpperLeg, rUpperLeg[0], rUpperLeg[1], rUpperLeg[2], blend);
    this.rotateBone(b.rightLowerLeg, rLowerLeg[0], rLowerLeg[1], rLowerLeg[2], blend);

    // Secondary motion on braids & crossbody bag
    b.braids.forEach((braid, i) => {
      const lag = Math.sin(t * 2.5 + i * 0.6) * 0.05 + (rootY > 0.05 ? -0.18 : 0);
      this.rotateBone(braid, lag, 0, Math.cos(t * 2.1 + i) * 0.04, Math.min(1, dt * 7));
    });
    if (b.bag) {
      this.rotateBone(b.bag, 0, 0, Math.sin(t * 2.2) * 0.02 + rootY * 0.15, Math.min(1, dt * 8));
    }

    // Facial expressions (blink, brows, mouth)
    this.updateFace(dt, t);
  }

  private updateFace(dt: number, t: number): void {
    const f = this.rig.face;
    if (!f.leftEye || !f.rightEye) return;

    this.nextBlink -= dt;
    if (this.nextBlink <= 0 && this.blinkTimer <= 0) {
      this.blinkTimer = 0.16;
      this.nextBlink = 2.8 + Math.random() * 2.8;
    }
    let eyeScaleY = 1.0;
    if (this.activeAction === "sleep") {
      eyeScaleY = 0.15;
    } else if (this.blinkTimer > 0) {
      this.blinkTimer = Math.max(0, this.blinkTimer - dt);
      eyeScaleY = Math.max(0.12, Math.abs(this.blinkTimer - 0.08) / 0.08);
    } else if (this.mood === "sleepy") {
      eyeScaleY = 0.62;
    } else if (this.mood === "surprised" as unknown || this.activeAction === "surprised") {
      eyeScaleY = 1.25;
    }
    f.leftEye.scale.y = THREE.MathUtils.lerp(f.leftEye.scale.y, eyeScaleY, Math.min(1, dt * 22));
    f.rightEye.scale.y = THREE.MathUtils.lerp(f.rightEye.scale.y, eyeScaleY, Math.min(1, dt * 22));

    if (f.leftBrow && f.rightBrow) {
      let browTilt = -0.14;
      let browY = 0.265;
      if (this.mood === "happy" || this.mood === "excited" || this.mood === "hyped") {
        browTilt = 0.12;
        browY = 0.28;
      } else if (this.mood === "curious") {
        browTilt = 0.08;
      } else if (this.mood === "focused") {
        browTilt = -0.24;
        browY = 0.252;
      }
      f.leftBrow.rotation.z = THREE.MathUtils.lerp(f.leftBrow.rotation.z, browTilt, Math.min(1, dt * 10));
      f.rightBrow.rotation.z = THREE.MathUtils.lerp(f.rightBrow.rotation.z, -browTilt, Math.min(1, dt * 10));
      f.leftBrow.position.y = THREE.MathUtils.lerp(f.leftBrow.position.y, browY, Math.min(1, dt * 10));
      f.rightBrow.position.y = THREE.MathUtils.lerp(f.rightBrow.position.y, browY, Math.min(1, dt * 10));
    }

    if (f.mouth) {
      let mouthScaleY = 1;
      let mouthScaleX = 1;
      if (this.isSpeaking) {
        mouthScaleY = 1.2 + Math.abs(Math.sin(t * 16)) * 1.4;
        mouthScaleX = 0.85 + Math.cos(t * 12) * 0.15;
      } else if (this.activeAction === "laugh" || this.activeAction === "celebrate") {
        mouthScaleY = 1.9;
        mouthScaleX = 1.25;
      } else if (this.activeAction === "surprised") {
        mouthScaleY = 2.0;
        mouthScaleX = 0.7;
      }
      f.mouth.scale.x = THREE.MathUtils.lerp(f.mouth.scale.x, mouthScaleX, Math.min(1, dt * 16));
      f.mouth.scale.y = THREE.MathUtils.lerp(f.mouth.scale.y, mouthScaleY, Math.min(1, dt * 16));
    }
  }
}

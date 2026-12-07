import * as THREE from "three";
import type { MascotAction, MascotMood, MascotProp } from "../shared/types";
import type { FingerChain, HandFingers, MascotRig } from "./rig";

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

const VOWELS = ["aa", "ih", "ou", "ee", "oh"] as const;
const tmpEuler = new THREE.Euler();
const tmpQuat = new THREE.Quaternion();
const tmpParentInv = new THREE.Quaternion();

export class MascotAnimator {
  private mood: MascotMood = "neutral";
  private prop: MascotProp = "none";
  private activeAction: MascotAction | null = null;
  private actionElapsed = 0;
  private isSpeaking = false;
  private nextBlink = 2.4;
  private blinkTimer = 0;
  private nextGaze = 1.8;
  private gazeX = 0;
  private gazeY = 0;
  private targetGazeX = 0;
  private targetGazeY = 0;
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

  private curlFinger(chain: FingerChain, side: 1 | -1, curl: number, spread: number, blend: number): void {
    // In VRM normalized bones, curling fingers inward is +/- Z depending on hand side
    const cz = side * curl;
    this.rotateBone(chain.proximal, 0, spread, cz, blend);
    this.rotateBone(chain.intermediate, 0, 0, cz * 0.9, blend);
    this.rotateBone(chain.distal, 0, 0, cz * 0.7, blend);
  }

  private animateHand(
    fingers: HandFingers | undefined,
    side: 1 | -1,
    curl: number,
    spread: number,
    typingPhase: number | null,
    blend: number,
  ): void {
    if (!fingers) return;
    const waveOffset = (idx: number) =>
      typingPhase !== null ? Math.max(0.1, curl + Math.sin(typingPhase + idx * 1.4) * 0.35) : curl;

    this.rotateBone(fingers.thumb.proximal, 0.15, side * 0.2, side * curl * 0.4, blend);
    this.rotateBone(fingers.thumb.intermediate, 0, 0, side * curl * 0.35, blend);
    this.curlFinger(fingers.index, side, waveOffset(0), side * spread * 0.6, blend);
    this.curlFinger(fingers.middle, side, waveOffset(1), side * spread * 0.15, blend);
    this.curlFinger(fingers.ring, side, waveOffset(2), -side * spread * 0.25, blend);
    this.curlFinger(fingers.little, side, waveOffset(3), -side * spread * 0.6, blend);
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
    const profile = this.rig.profile;

    // Grounded idle life (no floating Y bob on hips)
    const energy =
      (profile?.energy ?? 1.0) *
      (this.mood === "hyped" || this.mood === "excited" ? 1.35 : this.mood === "sleepy" ? 0.55 : 1.0);
    const breath = Math.sin(t * 2.1 * energy);
    const sway = Math.sin(t * 1.05 * energy);

    let rootY = 0;
    let rootRotY = 0;
    let hipsPos = [sway * 0.014, 0, 0];
    let hipsRot = [0, sway * 0.035, sway * 0.02];
    let spineRot = [breath * 0.028, 0, 0];
    let chestRot = [breath * 0.035, 0, 0];
    let headRot = [
      Math.sin(t * 0.85) * 0.035,
      Math.sin(t * 0.52) * 0.08,
      (profile?.headTilt ?? 0) + Math.sin(t * 0.68) * 0.028,
    ];
    let lUpperArm = [0.05, 0, 0.06 + breath * 0.02];
    let lLowerArm = [-0.24, 0, 0.04];
    let rUpperArm = [0.05, 0, -0.06 - breath * 0.02];
    let rLowerArm = [-0.24, 0, -0.04];
    let lUpperLeg = [0, 0, 0.02];
    let lLowerLeg = [0, 0, 0];
    let rUpperLeg = [0, 0, -0.02];
    let rLowerLeg = [0, 0, 0];

    let lFingerCurl = 0.32;
    let lFingerSpread = 0.04;
    let rFingerCurl = 0.32;
    let rFingerSpread = 0.04;
    let typingPhase: number | null = null;

    // Mood baseline adjustments (grounded)
    if (this.mood === "curious") {
      headRot[2] += 0.14;
      headRot[0] -= 0.05;
    } else if (this.mood === "focused") {
      spineRot[0] += 0.06;
      headRot[0] += 0.06;
    } else if (this.mood === "sleepy") {
      headRot[0] += 0.14 + Math.sin(t * 0.8) * 0.04;
      spineRot[0] += 0.07;
    }

    // Subtle speaking gesture
    if (this.isSpeaking) {
      headRot[0] += Math.sin(t * 7.5) * 0.035;
      headRot[2] += Math.sin(t * 4.0) * 0.045;
      lUpperArm[0] -= 0.18 + Math.sin(t * 4.6) * 0.07;
      lLowerArm[0] -= 0.4;
      lFingerCurl = 0.18;
      lFingerSpread = 0.1;
    }

    // Prop-holding posture when idle
    if (this.activeAction === null && this.prop !== "none") {
      if (this.prop === "laptop" || this.prop === "gamepad") {
        lUpperArm = [-0.55, -0.25, -0.18];
        lLowerArm = [-0.75, 0, -0.25];
        rUpperArm = [-0.55, 0.25, 0.18];
        rLowerArm = [-0.75, 0, 0.25];
        headRot[0] += 0.12;
        lFingerCurl = 0.55;
        rFingerCurl = 0.55;
      } else if (this.prop === "book") {
        lUpperArm = [-0.6, -0.22, -0.12];
        lLowerArm = [-0.65, 0, -0.2];
        rUpperArm = [-0.6, 0.22, 0.12];
        rLowerArm = [-0.65, 0, 0.2];
        headRot[0] += 0.18;
        lFingerCurl = 0.45;
        rFingerCurl = 0.45;
      } else if (
        this.prop === "water_bottle" ||
        this.prop === "coffee" ||
        this.prop === "comb" ||
        this.prop === "magnifying_glass"
      ) {
        rUpperArm = [-0.45, 0.1, 0.12];
        rLowerArm = [-0.72, 0, 0.08];
        rFingerCurl = 0.85;
      }
    }

    // Active action overrides
    const a = this.activeAction;
    const ae = this.actionElapsed;
    if (a === "jump") {
      const p = ae / ACTION_DURATIONS.jump;
      const arc = Math.sin(p * Math.PI);
      rootY = arc * 0.4;
      lUpperArm = [-0.5 * arc, 0, -1.25 * arc];
      rUpperArm = [-0.5 * arc, 0, 1.25 * arc];
      lUpperLeg = [-0.38 * arc, 0, -0.05];
      lLowerLeg = [0.68 * arc, 0, 0];
      rUpperLeg = [-0.38 * arc, 0, 0.05];
      rLowerLeg = [0.68 * arc, 0, 0];
      lFingerCurl = 0.1;
      rFingerCurl = 0.1;
    } else if (a === "wave") {
      const w = Math.sin(ae * 10);
      rUpperArm = [-0.35, -0.2, 1.45 + w * 0.22];
      rLowerArm = [-0.45, 0, 0.35 + w * 0.3];
      headRot[2] = -0.14;
      rFingerCurl = 0.06;
      rFingerSpread = 0.16;
    } else if (a === "dance") {
      const beat = Math.sin(ae * 8);
      const step = Math.cos(ae * 4);
      hipsPos[0] = step * 0.08;
      hipsRot[2] = step * 0.14;
      chestRot[1] = -step * 0.22;
      lUpperArm = [-0.7 + beat * 0.4, -0.2, -0.45];
      lLowerArm = [-0.9, 0, 0.2];
      rUpperArm = [-0.7 - beat * 0.4, 0.2, 0.45];
      rLowerArm = [-0.9, 0, -0.2];
      headRot[2] = step * 0.15;
    } else if (a === "spin") {
      const p = ae / ACTION_DURATIONS.spin;
      rootRotY = p * Math.PI * 2;
      rootY = Math.sin(p * Math.PI) * 0.14;
      lUpperArm = [0, 0, -0.5];
      rUpperArm = [0, 0, 0.5];
    } else if (a === "sleep") {
      spineRot[0] = 0.22;
      headRot = [0.35 + Math.sin(t * 1.4) * 0.04, 0.08, 0.12];
      lUpperArm = [0.15, 0, 0.08];
      rUpperArm = [0.15, 0, -0.08];
    } else if (a === "nod") {
      headRot[0] = 0.25 * Math.abs(Math.sin(ae * 8));
    } else if (a === "laugh") {
      const ch = Math.sin(ae * 14);
      chestRot[0] = -0.14 + ch * 0.08;
      headRot[0] = -0.2 + ch * 0.1;
      lUpperArm = [-0.4, -0.3, 0.2];
      lLowerArm = [-0.9, 0, 0.25];
      rUpperArm = [-0.4, 0.3, -0.2];
      rLowerArm = [-0.9, 0, -0.25];
    } else if (a === "think") {
      headRot = [-0.08, 0.2, 0.18];
      rUpperArm = [-0.95, 0.3, 0.2];
      rLowerArm = [-1.45, 0, -0.25];
      lUpperArm = [-0.2, -0.2, 0.15];
      lLowerArm = [-0.7, 0, 0.3];
      rFingerCurl = 0.7;
    } else if (a === "surprised") {
      const env = Math.sin((ae / ACTION_DURATIONS.surprised) * Math.PI);
      chestRot[0] = -0.18 * env;
      headRot[0] = -0.15 * env;
      lUpperArm = [-0.8 * env, 0, -0.65 * env];
      rUpperArm = [-0.8 * env, 0, 0.65 * env];
      lFingerCurl = 0.05;
      lFingerSpread = 0.2;
      rFingerCurl = 0.05;
      rFingerSpread = 0.2;
    } else if (a === "celebrate") {
      const jump = Math.abs(Math.sin(ae * 6.5));
      rootY = jump * 0.18;
      lUpperArm = [-0.3, -0.2, -1.6 - Math.sin(ae * 10) * 0.2];
      rUpperArm = [-0.3, 0.2, 1.6 + Math.sin(ae * 10) * 0.2];
      headRot[0] = -0.12;
      lFingerCurl = 0.1;
      rFingerCurl = 0.1;
    } else if (a === "type") {
      const tapL = Math.sin(ae * 18) * 0.12;
      const tapR = Math.cos(ae * 18) * 0.12;
      spineRot[0] = 0.12;
      headRot[0] = 0.18;
      lUpperArm = [-0.65, -0.28, -0.15];
      lLowerArm = [-0.85 + tapL, 0, -0.22];
      rUpperArm = [-0.65, 0.28, 0.15];
      rLowerArm = [-0.85 + tapR, 0, 0.22];
      typingPhase = ae * 18;
    } else if (a === "brush_hair") {
      const stroke = Math.sin(ae * 6);
      headRot[2] = -0.18 + stroke * 0.08;
      rUpperArm = [-1.1, -0.15, -1.0 + stroke * 0.22];
      rLowerArm = [-1.15 - stroke * 0.35, 0, 0.2];
      rFingerCurl = 0.85;
    } else if (a === "drink") {
      const sip = Math.sin(Math.min(1, ae / ACTION_DURATIONS.drink) * Math.PI);
      headRot[0] = -0.28 * sip;
      rUpperArm = [-1.1 * sip - 0.2, 0.25 * sip, 0.15];
      rLowerArm = [-1.25 * sip - 0.3, 0, -0.2 * sip];
      rFingerCurl = 0.85;
    } else if (a === "read") {
      headRot[0] = 0.22 + Math.sin(ae * 2) * 0.04;
      headRot[1] = Math.sin(ae * 1.5) * 0.12;
      lUpperArm = [-0.65, -0.22, -0.15];
      lLowerArm = [-0.75, 0, -0.22];
      rUpperArm = [-0.65, 0.22, 0.15];
      rLowerArm = [-0.75, 0, 0.22];
      lFingerCurl = 0.5;
      rFingerCurl = 0.5;
    } else if (a === "inspect") {
      spineRot[0] = 0.2;
      headRot = [0.06, -0.15, 0.12];
      rUpperArm = [-1.05, 0.32, 0.1];
      rLowerArm = [-0.95, 0, -0.15];
      rFingerCurl = 0.85;
    } else if (a === "chill") {
      hipsRot[2] = Math.sin(ae * 2) * 0.06;
      headRot[2] = Math.sin(ae * 1.6) * 0.1;
      lUpperArm = [0.1, 0, -0.12];
      rUpperArm = [-0.45, 0.15, 0.12];
      rLowerArm = [-0.85, 0, 0.1];
    }

    // Apply body transforms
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

    // Finger & hand animation (for all VRMs)
    this.animateHand(b.leftFingers, 1, lFingerCurl, lFingerSpread, typingPhase, blend);
    this.animateHand(b.rightFingers, -1, rFingerCurl, rFingerSpread, typingPhase !== null ? typingPhase + 1.2 : null, blend);

    // Secondary motion on procedural braids & bag
    b.braids.forEach((braid, i) => {
      const lag = Math.sin(t * 2.5 + i * 0.6) * 0.05 + (rootY > 0.05 ? -0.18 : 0);
      this.rotateBone(braid, lag, 0, Math.cos(t * 2.1 + i) * 0.04, Math.min(1, dt * 7));
    });
    if (b.bag) {
      this.rotateBone(b.bag, 0, 0, Math.sin(t * 2.2) * 0.02 + rootY * 0.15, Math.min(1, dt * 8));
    }

    // Eyes, gaze, lip-sync & expressions
    this.updateFaceAndVrm(dt, t);
    this.rig.vrm?.update(dt);
  }

  private updateFaceAndVrm(dt: number, t: number): void {
    // Blink & gaze timing
    this.nextBlink -= dt;
    if (this.nextBlink <= 0 && this.blinkTimer <= 0) {
      this.blinkTimer = 0.16;
      this.nextBlink = 2.4 + Math.random() * 2.8;
    }
    let blinkWeight = 0;
    if (this.activeAction === "sleep") {
      blinkWeight = 1.0;
    } else if (this.blinkTimer > 0) {
      this.blinkTimer = Math.max(0, this.blinkTimer - dt);
      blinkWeight = 1 - Math.abs(this.blinkTimer - 0.08) / 0.08;
    } else if (this.mood === "sleepy") {
      blinkWeight = 0.42;
    }

    const gazeSpeed = this.rig.profile?.gazeSpeed ?? 1.0;
    this.nextGaze -= dt * gazeSpeed;
    if (this.nextGaze <= 0) {
      this.nextGaze = 1.6 + Math.random() * 2.6;
      if (Math.random() < 0.45) {
        this.targetGazeX = 0;
        this.targetGazeY = 0;
      } else {
        this.targetGazeX = (Math.random() - 0.5) * 0.7;
        this.targetGazeY = (Math.random() - 0.35) * 0.45;
      }
    }
    this.gazeX = THREE.MathUtils.lerp(this.gazeX, this.targetGazeX, Math.min(1, dt * 8));
    this.gazeY = THREE.MathUtils.lerp(this.gazeY, this.targetGazeY, Math.min(1, dt * 8));

    // VRM 0.x / 1.0 Expression Manager + Eye Bones
    const vrm = this.rig.vrm;
    if (vrm) {
      const exp = vrm.expressionManager;
      if (exp) {
        exp.setValue("blink", blinkWeight);

        // Eye gaze expressions (for VRMs without eye bones)
        exp.setValue("lookLeft", Math.max(0, -this.gazeX * 0.7));
        exp.setValue("lookRight", Math.max(0, this.gazeX * 0.7));
        exp.setValue("lookUp", Math.max(0, this.gazeY * 0.7));
        exp.setValue("lookDown", Math.max(0, -this.gazeY * 0.7));

        // Mood expressions
        const activeMood =
          this.activeAction === "laugh" || this.activeAction === "celebrate"
            ? "excited"
            : this.activeAction === "surprised"
              ? "curious"
              : this.mood;

        exp.setValue("happy", activeMood === "happy" ? 0.65 : activeMood === "excited" || activeMood === "hyped" ? 0.95 : 0);
        exp.setValue("relaxed", activeMood === "playful" || activeMood === "sleepy" ? 0.55 : 0);
        exp.setValue("angry", activeMood === "focused" ? 0.25 : 0);
        exp.setValue("surprised", activeMood === "curious" ? 0.4 : 0);

        // Lip-sync vowels when speaking
        for (const v of VOWELS) exp.setValue(v, 0);
        if (this.isSpeaking) {
          const syllable = Math.floor(t * 9) % VOWELS.length;
          const amp = 0.35 + Math.abs(Math.sin(t * 14)) * 0.55;
          exp.setValue(VOWELS[syllable], amp);
        }
      }

      // Eye bones (e.g., AjoMajo, SnailKid)
      this.rotateBone(this.rig.bones.leftEye, -this.gazeY * 0.14, this.gazeX * 0.18, 0, Math.min(1, dt * 12));
      this.rotateBone(this.rig.bones.rightEye, -this.gazeY * 0.14, this.gazeX * 0.18, 0, Math.min(1, dt * 12));
      return;
    }

    // Procedural character fallback face
    const f = this.rig.face;
    if (!f.leftEye || !f.rightEye) return;
    const eyeScaleY = Math.max(0.12, 1 - blinkWeight);
    f.leftEye.scale.y = THREE.MathUtils.lerp(f.leftEye.scale.y, eyeScaleY, Math.min(1, dt * 22));
    f.rightEye.scale.y = THREE.MathUtils.lerp(f.rightEye.scale.y, eyeScaleY, Math.min(1, dt * 22));
    if (f.mouth) {
      const mouthScaleY = this.isSpeaking ? 1.2 + Math.abs(Math.sin(t * 16)) * 1.4 : 1;
      f.mouth.scale.y = THREE.MathUtils.lerp(f.mouth.scale.y, mouthScaleY, Math.min(1, dt * 16));
    }
  }
}

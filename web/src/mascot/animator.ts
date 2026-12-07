import * as THREE from "three";
import type { MascotAction, MascotMood, MascotProp } from "../shared/types";
import { solveArm } from "./ik";
import type { CarryMod, HeldGrips, PropManager } from "./props";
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
const poleL = new THREE.Vector3();
const poleR = new THREE.Vector3();
const rootQuat = new THREE.Quaternion();
const waveTarget = new THREE.Vector3();
const waveOffset = new THREE.Vector3();
const wavePole = new THREE.Vector3();

/** Seconds the mascot keeps watching the pointer after it last moved. */
const CURSOR_ATTENTION = 7;
const MAX_GAZE_YAW = 0.9;
const MAX_GAZE_PITCH = 0.55;

type FidgetKind = "stretch" | "shrug" | "glance_down" | "look_around";
const FIDGET_SECS: Record<FidgetKind, number> = { stretch: 2.4, shrug: 1.1, glance_down: 1.7, look_around: 2.8 };

const rand = (a: number, b: number) => a + Math.random() * (b - a);
const clamp = THREE.MathUtils.clamp;
const smoothstep = (x: number) => {
  const t = clamp(x, 0, 1);
  return t * t * (3 - 2 * t);
};
/** 0 -> 1 -> 0 over p in 0..1, with a flat top. */
const envelope = (p: number, ramp = 0.25) => smoothstep(p / ramp) * smoothstep((1 - p) / ramp);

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

  private props: PropManager | null = null;
  private mod: CarryMod = { pos: [0, 0, 0], rot: [0, 0, 0], tapLeft: 0, tapRight: 0 };
  private rightX = 1;
  private lookTarget = new THREE.Object3D();
  private eyeAnchor = new THREE.Vector3(0, 1.5, 0);

  private breathPhase = Math.random() * 6;
  private stance = 0;
  private stanceTarget = 0;
  private nextShift = rand(2, 4);
  private fidget: { kind: FidgetKind; t: number } | null = null;
  private nextFidget = rand(5, 9);

  private cursorX = 0;
  private cursorY = 0;
  private cursorAt = -Infinity;
  private attendUntil = 0;
  private eyeYaw = 0;
  private eyePitch = 0;
  private headYaw = 0;
  private headPitch = 0;
  private chestYaw = 0;
  private saccadeX = 0;
  private saccadeY = 0;
  private nextSaccade = rand(0.4, 1.4);
  private lastGazeTx = 0;
  private lastGazeTy = 0;

  constructor(private rig: MascotRig) {
    rig.root.updateMatrixWorld(true);
    const b = rig.bones;
    if (b.leftUpperArm && b.rightUpperArm) {
      const l = rig.root.worldToLocal(b.leftUpperArm.getWorldPosition(new THREE.Vector3()));
      const r = rig.root.worldToLocal(b.rightUpperArm.getWorldPosition(new THREE.Vector3()));
      this.rightX = r.x >= l.x ? 1 : -1;
    }
    if (b.head) {
      rig.root.worldToLocal(b.head.getWorldPosition(this.eyeAnchor));
    }
    rig.root.add(this.lookTarget);
    if (rig.vrm?.lookAt) rig.vrm.lookAt.target = this.lookTarget;
  }

  bindProps(props: PropManager): void {
    this.props = props;
  }

  /** Where the pointer is relative to the mascot: -1..1 across the screen, y up. */
  setLook(x: number, y: number): void {
    this.cursorX = clamp(x, -1, 1);
    this.cursorY = clamp(y, -1, 1);
    this.cursorAt = this.elapsed;
  }

  /** Looks at the camera for a moment, as when a viewer message arrives. */
  attend(): void {
    this.attendUntil = this.elapsed + 1.3;
  }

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

    const held = this.props?.held ?? null;
    const energy =
      (profile?.energy ?? 1.0) *
      (this.mood === "hyped" || this.mood === "excited" ? 1.35 : this.mood === "sleepy" ? 0.55 : 1.0);

    // Breathing: slow, slightly irregular, carried by the chest and shoulders rather than the whole body.
    this.breathPhase += dt * ((Math.PI * 2) / 3.8) * energy * (1 + 0.15 * Math.sin(t * 0.37));
    const breath = Math.sin(this.breathPhase);

    // Weight shift: settle onto one leg for a few seconds, then ease to the other.
    this.nextShift -= dt;
    if (this.nextShift <= 0) {
      this.stanceTarget = (this.stanceTarget > 0 ? -1 : 1) * rand(0.55, 1);
      this.nextShift = rand(3.5, 8) / energy;
    }
    this.stance += (this.stanceTarget - this.stance) * (1 - Math.exp(-dt * 2.2));
    const s = this.stance;
    const rx = this.rightX;
    const relaxedLeft = Math.max(0, s);
    const relaxedRight = Math.max(0, -s);

    // Fidgets break up stillness; they only start while idle.
    const idleNow = this.activeAction === null && !this.isSpeaking && this.mood !== "sleepy";
    if (this.fidget) {
      this.fidget.t += dt;
      if (this.fidget.t >= FIDGET_SECS[this.fidget.kind]) {
        this.fidget = null;
        this.nextFidget = rand(6, 14) / energy;
      }
    } else if (idleNow) {
      this.nextFidget -= dt;
      if (this.nextFidget <= 0) {
        const kinds: FidgetKind[] = held ? ["glance_down", "look_around", "shrug"] : ["stretch", "shrug", "glance_down", "look_around"];
        this.fidget = { kind: kinds[Math.floor(Math.random() * kinds.length)], t: 0 };
      }
    }
    const fp = this.fidget ? this.fidget.t / FIDGET_SECS[this.fidget.kind] : 0;
    const fenv = this.fidget ? envelope(fp, 0.3) : 0;
    const stretch = this.fidget?.kind === "stretch" ? fenv : 0;
    const shrug = this.fidget?.kind === "shrug" ? fenv : 0;

    let rootY = 0;
    let rootRotY = 0;
    let hipsPos = [rx * s * 0.022, 0, 0];
    let hipsRot = [0, 0, rx * s * 0.03];
    let spineRot = [breath * 0.01 + stretch * -0.05, 0, -rx * s * 0.012];
    let chestRot = [breath * 0.016 + stretch * -0.06, 0, -rx * s * 0.022];
    let headRot = [
      Math.sin(t * 0.85) * 0.015 - stretch * 0.08,
      0,
      (profile?.headTilt ?? 0) + rx * s * 0.015 + Math.sin(t * 0.68) * 0.012 + stretch * Math.sin(fp * Math.PI * 2) * 0.2,
    ];
    let lUpperArm = [0.05, 0, 0.06 + breath * 0.01];
    let lLowerArm = [-0.24, 0, 0.04];
    let rUpperArm = [0.05, 0, -0.06 - breath * 0.01];
    let rLowerArm = [-0.24, 0, -0.04];
    let lUpperLeg = [-0.045 * relaxedLeft, 0, 0.02];
    let lLowerLeg = [0.075 * relaxedLeft, 0, 0];
    let rUpperLeg = [-0.045 * relaxedRight, 0, -0.02];
    let rLowerLeg = [0.075 * relaxedRight, 0, 0];
    const shoulderLift = (breath * 0.5 + 0.5) * 0.015 + shrug * 0.2;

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
    } else if (this.mood === "hyped" || this.mood === "excited") {
      rootY += Math.abs(Math.sin(t * 5.2)) * 0.018;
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

    // Holding a prop: bring the arms up to where the prop sits; IK finishes the job below.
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
      const crouch = smoothstep(p / 0.2) * (1 - smoothstep((p - 0.2) / 0.1));
      const air = clamp((p - 0.2) / 0.62, 0, 1);
      const arc = Math.sin(air * Math.PI);
      const land = smoothstep((p - 0.82) / 0.06) * (1 - smoothstep((p - 0.88) / 0.12));
      const squash = Math.max(crouch, land * 0.6);
      rootY = arc * 0.4 - squash * 0.07;
      spineRot[0] += squash * 0.18;
      headRot[0] += squash * 0.1 - arc * 0.1;
      lUpperArm = [0.35 * crouch - 0.5 * arc, 0, -1.25 * arc + 0.1 * crouch];
      rUpperArm = [0.35 * crouch - 0.5 * arc, 0, 1.25 * arc - 0.1 * crouch];
      lUpperLeg = [-0.38 * arc - 0.5 * squash, 0, -0.05];
      lLowerLeg = [0.68 * arc + 0.9 * squash, 0, 0];
      rUpperLeg = [-0.38 * arc - 0.5 * squash, 0, 0.05];
      rLowerLeg = [0.68 * arc + 0.9 * squash, 0, 0];
      lFingerCurl = 0.1;
      rFingerCurl = 0.1;
    } else if (a === "wave") {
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

    // Where the eyes, head and chest are pointed: eyes lead, head follows, chest joins in last.
    const gaze = this.computeGaze(dt, a, held !== null);
    this.headYaw += (gaze.x * MAX_GAZE_YAW * 0.55 - this.headYaw) * (1 - Math.exp(-dt * 4.2));
    this.headPitch += (-gaze.y * MAX_GAZE_PITCH * 0.5 - this.headPitch) * (1 - Math.exp(-dt * 4.2));
    this.chestYaw += (gaze.x * MAX_GAZE_YAW * 0.14 - this.chestYaw) * (1 - Math.exp(-dt * 2.2));
    if (this.activeAction !== "spin") {
      headRot[0] += this.headPitch;
      headRot[1] += this.headYaw;
      chestRot[1] += this.chestYaw;
      hipsRot[1] += this.chestYaw * 0.35;
    }

    // Apply body transforms
    this.offsetPos(this.rig.root, 0, rootY, 0, blend);
    this.rotateBone(this.rig.root, 0, rootRotY, 0, blend);
    this.offsetPos(b.hips, hipsPos[0], hipsPos[1], hipsPos[2], blend);
    this.rotateBone(b.hips, hipsRot[0], hipsRot[1], hipsRot[2], blend);
    this.rotateBone(b.spine, spineRot[0], spineRot[1], spineRot[2], blend);
    this.rotateBone(b.chest, chestRot[0], chestRot[1], chestRot[2], blend);
    this.rotateBone(b.head, headRot[0], headRot[1], headRot[2], blend);
    this.rotateBone(b.leftShoulder, 0, 0, -shoulderLift, blend);
    this.rotateBone(b.rightShoulder, 0, 0, shoulderLift, blend);

    this.rotateBone(b.leftUpperArm, lUpperArm[0], lUpperArm[1], lUpperArm[2], blend);
    this.rotateBone(b.leftLowerArm, lLowerArm[0], lLowerArm[1], lLowerArm[2], blend);
    this.rotateBone(b.rightUpperArm, rUpperArm[0], rUpperArm[1], rUpperArm[2], blend);
    this.rotateBone(b.rightLowerArm, rLowerArm[0], rLowerArm[1], rLowerArm[2], blend);

    this.rotateBone(b.leftUpperLeg, lUpperLeg[0], lUpperLeg[1], lUpperLeg[2], blend);
    this.rotateBone(b.leftLowerLeg, lLowerLeg[0], lLowerLeg[1], lLowerLeg[2], blend);
    this.rotateBone(b.rightUpperLeg, rUpperLeg[0], rUpperLeg[1], rUpperLeg[2], blend);
    this.rotateBone(b.rightLowerLeg, rLowerLeg[0], rLowerLeg[1], rLowerLeg[2], blend);

    // The prop follows the chest, then the held arms are solved onto its grips.
    this.props?.setMod(this.carryMod(a, ae));
    this.rig.root.updateMatrixWorld(true);
    this.props?.update(dt);
    const grips = this.props?.currentGrips ?? null;
    if (held && grips) {
      lFingerCurl = held.left ? grips.curl : lFingerCurl;
      rFingerCurl = grips.curl;
      typingPhase = a === "type" ? ae * 18 : null;
      this.reachArms(grips, held, blend);
    }

    if (a === "wave") this.waveArm(ae, held);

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
    this.updateFaceAndVrm(dt, t, gaze);
    this.rig.vrm?.update(dt);
  }

  /** Raises the free arm and sways the hand; the right arm waves unless it is holding something. */
  private waveArm(ae: number, held: { left: boolean; right: boolean } | null): void {
    const b = this.rig.bones;
    const useRight = !held?.right;
    const upper = useRight ? b.rightUpperArm : b.leftUpperArm;
    const lower = useRight ? b.rightLowerArm : b.leftLowerArm;
    const hand = useRight ? b.rightHand : b.leftHand;
    if (!upper || !lower || !hand) return;
    const side = useRight ? this.rightX : -this.rightX;
    const reach = this.props?.reach ?? 0.5;
    const env = envelope(ae / ACTION_DURATIONS.wave, 0.2);
    const sway = Math.sin(ae * 10);
    this.rig.root.getWorldQuaternion(rootQuat);
    upper.getWorldPosition(waveTarget);
    waveOffset
      .set(side * (0.5 + sway * 0.13) * reach, (0.62 + Math.cos(ae * 10) * 0.04) * reach, 0.2 * reach)
      .applyQuaternion(rootQuat);
    waveTarget.add(waveOffset);
    wavePole.set(side * 0.3, -1, -0.2).applyQuaternion(rootQuat);
    solveArm({ upper, lower, hand }, waveTarget, wavePole, env);
    this.rotateBone(hand, 0, 0, side * sway * 0.35 * env, Math.min(1, env));
  }

  private reachArms(
    grips: HeldGrips,
    held: { left: boolean; right: boolean },
    blend: number,
  ): void {
    const b = this.rig.bones;
    this.rig.root.getWorldQuaternion(rootQuat);
    const out = 0.55;
    poleR.set(this.rightX * out, -0.8, -0.5).applyQuaternion(rootQuat);
    poleL.set(-this.rightX * out, -0.8, -0.5).applyQuaternion(rootQuat);
    const [ex, ey, ez] = grips.handEuler;
    const handBlend = Math.min(1, blend * 1.5) * grips.weight;
    if (held.left && grips.left && b.leftUpperArm && b.leftLowerArm && b.leftHand) {
      solveArm({ upper: b.leftUpperArm, lower: b.leftLowerArm, hand: b.leftHand }, grips.left, poleL, grips.weight);
      this.rotateBone(b.leftHand, ex, -ey, -ez, handBlend);
    }
    if (held.right && grips.right && b.rightUpperArm && b.rightLowerArm && b.rightHand) {
      solveArm({ upper: b.rightUpperArm, lower: b.rightLowerArm, hand: b.rightHand }, grips.right, poleR, grips.weight);
      this.rotateBone(b.rightHand, ex, ey, ez, handBlend);
    }
  }

  /** How the current action moves the prop; the held hands follow it. */
  private carryMod(action: MascotAction | null, ae: number): CarryMod {
    const m = this.mod;
    m.pos[0] = m.pos[1] = m.pos[2] = 0;
    m.rot[0] = m.rot[1] = m.rot[2] = 0;
    m.tapLeft = m.tapRight = 0;
    if (!action) {
      if (this.prop === "laptop" || this.prop === "book") m.rot[0] += Math.sin(this.elapsed * 0.9) * 0.015;
      return m;
    }
    const dur = ACTION_DURATIONS[action];
    const env = Number.isFinite(dur) ? envelope(ae / dur, 0.3) : 0;
    switch (action) {
      case "drink":
        m.pos[0] = -0.3 * env;
        m.pos[1] = 0.68 * env;
        m.pos[2] = -0.4 * env;
        m.rot[0] = -0.9 * env;
        break;
      case "brush_hair":
        m.pos[0] = (-0.1 + Math.sin(ae * 6) * 0.04) * env;
        m.pos[1] = 0.78 * env;
        m.pos[2] = -0.25 * env;
        m.rot[2] = -0.5 * env;
        break;
      case "inspect":
        m.pos[0] = -0.1 * env;
        m.pos[1] = 0.45 * env;
        m.pos[2] = 0.15 * env;
        m.rot[1] = Math.sin(ae * 3) * 0.2 * env;
        break;
      case "type":
        m.tapLeft = Math.max(0, Math.sin(ae * 18)) * 0.02;
        m.tapRight = Math.max(0, Math.cos(ae * 18)) * 0.02;
        break;
      case "read":
        m.pos[1] = 0.12 * env;
        m.pos[2] = -0.05 * env;
        m.rot[0] = -0.25 * env;
        break;
      case "celebrate":
        m.pos[1] = 0.85 * env;
        m.pos[2] = -0.1 * env;
        break;
      case "surprised":
        m.pos[1] = -0.1 * env;
        m.pos[2] = -0.2 * env;
        break;
      case "dance":
        m.pos[0] = Math.sin(ae * 4) * 0.08;
        m.pos[1] = Math.abs(Math.sin(ae * 8)) * 0.06;
        break;
      case "laugh":
        m.pos[1] = Math.abs(Math.sin(ae * 14)) * 0.04;
        break;
      default:
        break;
    }
    return m;
  }

  /** Eyes lead and the head follows. Returns the point of attention, -1..1 on each axis with y up. */
  private computeGaze(dt: number, action: MascotAction | null, holding: boolean): { x: number; y: number } {
    this.nextGaze -= dt * (this.rig.profile?.gazeSpeed ?? 1);
    if (this.nextGaze <= 0) {
      this.nextGaze = rand(1.6, 4.2);
      const centre = Math.random() < 0.45;
      this.targetGazeX = centre ? 0 : (Math.random() - 0.5) * 0.7;
      this.targetGazeY = centre ? 0 : (Math.random() - 0.35) * 0.45;
    }

    let tx = this.targetGazeX;
    let ty = this.targetGazeY;
    const kind = this.fidget?.kind;
    const fp = this.fidget ? this.fidget.t / FIDGET_SECS[this.fidget.kind] : 0;
    if (action === "sleep") {
      tx = 0;
      ty = -0.5;
    } else if (this.isSpeaking || action === "wave" || this.elapsed < this.attendUntil) {
      tx = 0;
      ty = 0.05;
    } else if (kind === "glance_down") {
      tx = 0.15;
      ty = -0.65 * envelope(fp, 0.3);
    } else if (kind === "look_around") {
      tx = Math.sin(fp * Math.PI * 2) * 0.6;
      ty = 0.05;
    } else if (this.elapsed - this.cursorAt < CURSOR_ATTENTION) {
      tx = this.cursorX;
      ty = this.cursorY;
    } else if (holding && (this.prop === "laptop" || this.prop === "book" || this.prop === "gamepad")) {
      tx *= 0.3;
      ty = -0.45 + ty * 0.2;
    }

    // Eyes flick between fixations a little, like real ones.
    this.nextSaccade -= dt;
    if (this.nextSaccade <= 0) {
      this.nextSaccade = rand(0.35, 1.6);
      this.saccadeX = (Math.random() - 0.5) * 0.08;
      this.saccadeY = (Math.random() - 0.5) * 0.06;
    }

    // A big change of attention often comes with a blink.
    if (Math.hypot(tx - this.lastGazeTx, ty - this.lastGazeTy) > 0.55 && this.blinkTimer <= 0 && Math.random() < 0.7) {
      this.blinkTimer = 0.16;
    }
    this.lastGazeTx = tx;
    this.lastGazeTy = ty;

    const rate = 1 - Math.exp(-dt * 14);
    this.eyeYaw += (tx + this.saccadeX - this.eyeYaw) * rate;
    this.eyePitch += (ty + this.saccadeY - this.eyePitch) * rate;
    this.gazeX = this.eyeYaw;
    this.gazeY = this.eyePitch;

    const yaw = this.eyeYaw * MAX_GAZE_YAW;
    const pitch = this.eyePitch * MAX_GAZE_PITCH;
    this.lookTarget.position
      .set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch))
      .multiplyScalar(3)
      .add(this.eyeAnchor);
    return { x: tx, y: ty };
  }

  private updateFaceAndVrm(dt: number, t: number, _gaze: { x: number; y: number }): void {
    // Blink & gaze timing
    this.nextBlink -= dt;
    if (this.nextBlink <= 0 && this.blinkTimer <= 0) {
      this.blinkTimer = 0.16;
      this.nextBlink = Math.random() < 0.18 ? 0.3 : 2.4 + Math.random() * 2.8;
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

    // VRM 0.x / 1.0 Expression Manager + Eye Bones
    const vrm = this.rig.vrm;
    if (vrm) {
      const exp = vrm.expressionManager;
      if (exp) {
        exp.setValue("blink", blinkWeight);

        // Models without a look-at setup get the gaze through expressions instead.
        if (!vrm.lookAt) {
          exp.setValue("lookLeft", Math.max(0, -this.gazeX * 0.7));
          exp.setValue("lookRight", Math.max(0, this.gazeX * 0.7));
          exp.setValue("lookUp", Math.max(0, this.gazeY * 0.7));
          exp.setValue("lookDown", Math.max(0, -this.gazeY * 0.7));
        }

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

      if (!vrm.lookAt) {
        this.rotateBone(this.rig.bones.leftEye, -this.gazeY * 0.14, this.gazeX * 0.18, 0, Math.min(1, dt * 12));
        this.rotateBone(this.rig.bones.rightEye, -this.gazeY * 0.14, this.gazeX * 0.18, 0, Math.min(1, dt * 12));
      }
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

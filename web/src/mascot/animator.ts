import * as THREE from "three";
import type { MascotAction, MascotMood, MascotProp } from "../shared/types";
import { orientFoot, solveArm, solveLimb, twistHand } from "./ik";
import type { CarryMod, HeldGrips, PropManager } from "./props";
import type { FingerChain, HandFingers, MascotRig } from "./rig";

const ACTION_DURATIONS: Record<MascotAction, number> = {
  jump: 1.05,
  wave: 1.8,
  dance: 2.4,
  spin: 1.1,
  sleep: Infinity,
  nod: 1.1,
  laugh: 1.7,
  think: 2.1,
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
const kneePoleL = new THREE.Vector3();
const kneePoleR = new THREE.Vector3();
const footTargetL = new THREE.Vector3();
const footTargetR = new THREE.Vector3();
const rootQuat = new THREE.Quaternion();
const worldUp = new THREE.Vector3();
const waveTarget = new THREE.Vector3();
const waveOffset = new THREE.Vector3();
const wavePole = new THREE.Vector3();
const thinkTarget = new THREE.Vector3();
const thinkPole = new THREE.Vector3();

/** Seconds the mascot keeps watching the pointer after it last moved. */
const CURSOR_ATTENTION = 7;
const MAX_GAZE_YAW = 0.9;
const MAX_GAZE_PITCH = 0.55;

type FidgetKind = "stretch" | "shrug" | "glance_down" | "look_around" | "toe_tap" | "knee_bounce";
const FIDGET_SECS: Record<FidgetKind, number> = {
  stretch: 2.4,
  shrug: 1.1,
  glance_down: 1.7,
  look_around: 2.8,
  toe_tap: 1.6,
  knee_bounce: 1.2,
};

interface FootStepState {
  x: number;
  z: number;
  fromX: number;
  fromZ: number;
  toX: number;
  toZ: number;
  t: number;
  dur: number;
}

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
  private mod: CarryMod = {
    pos: [0, 0, 0],
    rot: [0, 0, 0],
    action: null,
    actionElapsed: 0,
    actionEnv: 0,
    tapLeft: 0,
    tapRight: 0,
  };
  private rightX = -1;
  private leftSideX = 1;
  private legLen = 0.55;
  private hipWidth = 0.2;
  private hasLegIk = false;
  private hasEyeBones = false;
  private leftFootHome = new THREE.Vector3(0.1, 0.1, 0);
  private rightFootHome = new THREE.Vector3(-0.1, 0.1, 0);
  private lookTarget = new THREE.Object3D();
  private eyeAnchor = new THREE.Vector3(0, 1.5, 0);

  private breathPhase = Math.random() * 6;
  /** Weight distribution in root X: +1 = over left (+X) foot, -1 = over right (-X) foot. */
  private shiftX = 0.35;
  private shiftTarget = 0.45;
  private nextShift = rand(2.2, 4.2);
  private fidget: { kind: FidgetKind; t: number } | null = null;
  private nextFidget = rand(4.5, 8.5);

  private leftStep: FootStepState = { x: 0, z: 0.012, fromX: 0, fromZ: 0, toX: 0, toZ: 0.012, t: 1, dur: 0.35 };
  private rightStep: FootStepState = { x: 0, z: -0.01, fromX: 0, fromZ: 0, toX: 0, toZ: -0.01, t: 1, dur: 0.35 };

  // Smoothed lower-body channels so Leg IK solves with zero foot slip
  private smoothHipPos = new THREE.Vector3();
  private smoothHipRot = new THREE.Vector3();
  private smoothRootY = 0;

  // Secondary spring-damper follow-through for head, hair & Leaf Boy's sprout
  private lastPelvisY = 0;
  private lastPelvisX = 0;
  private lastVelY = 0;
  private lastVelX = 0;
  private springInit = false;
  private headSpringPitch = 0;
  private headSpringPitchVel = 0;
  private headSpringRoll = 0;
  private headSpringRollVel = 0;

  private cursorX = 0;
  private cursorY = 0;
  private cursorAt = -Infinity;
  private lastCursorMoveAt = -Infinity;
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
    const at = (o: THREE.Object3D) => rig.root.worldToLocal(o.getWorldPosition(new THREE.Vector3()));

    if (b.leftUpperArm && b.rightUpperArm) {
      const l = at(b.leftUpperArm);
      const r = at(b.rightUpperArm);
      this.rightX = r.x >= l.x ? 1 : -1;
      this.leftSideX = -this.rightX;
    }
    if (b.head) {
      this.eyeAnchor.copy(at(b.head));
    }
    if (
      b.leftUpperLeg &&
      b.leftLowerLeg &&
      b.leftFoot &&
      b.rightUpperLeg &&
      b.rightLowerLeg &&
      b.rightFoot
    ) {
      this.hasLegIk = true;
      this.leftFootHome.copy(at(b.leftFoot));
      this.rightFootHome.copy(at(b.rightFoot));
      const lUp = at(b.leftUpperLeg);
      const lMid = at(b.leftLowerLeg);
      const rUp = at(b.rightUpperLeg);
      const rMid = at(b.rightLowerLeg);
      this.legLen =
        rig.anatomy?.legLen ??
        (lUp.distanceTo(lMid) + lMid.distanceTo(this.leftFootHome) + rUp.distanceTo(rMid) + rMid.distanceTo(this.rightFootHome)) *
          0.5;
      this.hipWidth = rig.anatomy?.hipWidth ?? Math.abs(lUp.x - rUp.x);
    }

    this.hasEyeBones = rig.anatomy?.hasEyeBones ?? Boolean(b.leftEye && b.rightEye);
    rig.root.add(this.lookTarget);
    if (rig.vrm?.lookAt) {
      rig.vrm.lookAt.target = this.hasEyeBones ? this.lookTarget : undefined;
    }
  }

  bindProps(props: PropManager): void {
    this.props = props;
  }

  /** Where the pointer is relative to the mascot: -1..1 across the screen, y up. */
  setLook(x: number, y: number): void {
    const nx = clamp(x, -1, 1);
    const ny = clamp(y, -1, 1);
    if (Math.hypot(nx - this.cursorX, ny - this.cursorY) > 0.015) {
      this.lastCursorMoveAt = this.elapsed;
    }
    this.cursorX = nx;
    this.cursorY = ny;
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

  private resetBone(bone: THREE.Object3D | undefined): void {
    if (!bone) return;
    const rest = this.rig.restPoses.get(bone);
    if (rest) bone.quaternion.copy(rest.quat);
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
    const tx = rest.pos.x + dx * s;
    const ty = rest.pos.y + dy * s;
    const tz = rest.pos.z + dz * s;
    if (blend >= 0.999) {
      bone.position.set(tx, ty, tz);
    } else {
      bone.position.x += (tx - bone.position.x) * blend;
      bone.position.y += (ty - bone.position.y) * blend;
      bone.position.z += (tz - bone.position.z) * blend;
    }
  }

  private curlFinger(chain: FingerChain, side: 1 | -1, curl: number, spread: number, blend: number): void {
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

  private triggerStep(foot: FootStepState, toX: number, toZ: number, dur = 0.36): void {
    if (foot.t < 1) return;
    foot.fromX = foot.x;
    foot.fromZ = foot.z;
    foot.toX = toX;
    foot.toZ = toZ;
    foot.t = 0;
    foot.dur = dur;
  }

  private advanceStep(foot: FootStepState, dt: number): number {
    if (foot.t >= 1) {
      foot.x = foot.toX;
      foot.z = foot.toZ;
      return 0;
    }
    foot.t = Math.min(1, foot.t + dt / foot.dur);
    const s = smoothstep(foot.t);
    foot.x = THREE.MathUtils.lerp(foot.fromX, foot.toX, s);
    foot.z = THREE.MathUtils.lerp(foot.fromZ, foot.toZ, s);
    return Math.sin(foot.t * Math.PI);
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
    const L = this.legLen;
    const W = this.hipWidth;
    const lx = this.leftSideX;

    const held = this.props?.held ?? null;
    const energy =
      (profile?.energy ?? 1.0) *
      (this.mood === "hyped" || this.mood === "excited" ? 1.35 : this.mood === "sleepy" ? 0.55 : 1.0);

    // Breathing: slow, slightly irregular, carried by the chest, shoulders and a subtle knee micro-flex.
    this.breathPhase += dt * ((Math.PI * 2) / 3.7) * energy * (1 + 0.15 * Math.sin(t * 0.37));
    const breath = Math.sin(this.breathPhase);

    // Weight shift & occasional natural micro-step so feet feel alive rather than bolted down.
    this.nextShift -= dt;
    if (this.nextShift <= 0) {
      const nextSide = this.shiftTarget >= 0 ? -1 : 1;
      this.shiftTarget = nextSide * rand(0.5, 0.92);
      this.nextShift = rand(2.6, 5.4) / energy;
      if (this.activeAction === null && Math.random() < 0.72) {
        const stepFoot = nextSide > 0 ? this.leftStep : this.rightStep;
        const sideSign = nextSide > 0 ? lx : -lx;
        this.triggerStep(
          stepFoot,
          sideSign * rand(-0.015, 0.045) * W,
          rand(-0.04, 0.055) * L,
          rand(0.32, 0.44),
        );
      }
    }
    this.shiftX += (this.shiftTarget - this.shiftX) * (1 - Math.exp(-dt * 2.6));
    const shiftPassing = Math.abs(this.shiftTarget - this.shiftX);

    const stepArcL = this.advanceStep(this.leftStep, dt);
    const stepArcR = this.advanceStep(this.rightStep, dt);

    // Fidgets break up stillness (including lower-body toe taps & knee bounces).
    const idleNow = this.activeAction === null && !this.isSpeaking && this.mood !== "sleepy";
    if (this.fidget) {
      this.fidget.t += dt;
      if (this.fidget.t >= FIDGET_SECS[this.fidget.kind]) {
        this.fidget = null;
        this.nextFidget = rand(3.5, 7.5) / energy;
      }
    } else if (idleNow) {
      this.nextFidget -= dt;
      if (this.nextFidget <= 0) {
        const kinds: FidgetKind[] = held
          ? ["glance_down", "look_around", "shrug", "toe_tap", "knee_bounce"]
          : ["stretch", "shrug", "glance_down", "look_around", "toe_tap", "knee_bounce"];
        this.fidget = { kind: kinds[Math.floor(Math.random() * kinds.length)], t: 0 };
      }
    }
    const fp = this.fidget ? this.fidget.t / FIDGET_SECS[this.fidget.kind] : 0;
    const fenv = this.fidget ? envelope(fp, 0.28) : 0;
    const stretch = this.fidget?.kind === "stretch" ? fenv : 0;
    const shrug = this.fidget?.kind === "shrug" ? fenv : 0;
    const kneeBounce = this.fidget?.kind === "knee_bounce" ? Math.sin(fp * Math.PI * 2) * Math.sin(fp * Math.PI) : 0;
    const fidgetToeTap =
      this.fidget?.kind === "toe_tap" ? Math.max(0, Math.sin(fp * Math.PI * 5)) * envelope(fp, 0.18) : 0;

    // Gentle music groove when wearing headphones or in playful/hyped moods
    const headphoneGroove =
      this.activeAction === null && this.prop === "headphones" ? Math.max(0, Math.sin(t * 4.6)) : 0;

    const a = this.activeAction;
    const ae = this.actionElapsed;

    // Contrapposto baseline: weight over supporting foot, soft bent knees, opposite hip & shoulder counter-tilt
    let activeShift = this.shiftX;
    if (a === "wave") activeShift = (held?.right ? -lx : lx) * 0.78;
    else if (a === "think" || a === "chill") activeShift = lx * 0.85;
    else if (a === "drink" || a === "brush_hair") activeShift = lx * 0.55;
    else if (a === "jump" || a === "spin" || a === "celebrate") activeShift *= 0.2;

    const unloadL = clamp(-activeShift * lx, 0, 1);
    const unloadR = clamp(activeShift * lx, 0, 1);

    let rootY = 0;
    let rootRotY = 0;
    // Soft living knee bend at all times (never rigid 180-deg locked knees)
    let hipSink =
      (0.024 +
        (breath * 0.5 + 0.5) * 0.007 +
        shiftPassing * 0.014 +
        activeShift * activeShift * 0.01 +
        Math.max(0, kneeBounce) * 0.032 +
        headphoneGroove * 0.012) *
      L;

    let hipsPos: [number, number, number] = [
      activeShift * W * 0.34,
      -hipSink,
      Math.sin(t * 0.73) * 0.008 * L,
    ];
    let hipsRot: [number, number, number] = [0.02, -activeShift * 0.04, activeShift * 0.055];
    let spineRot: [number, number, number] = [
      breath * 0.012 + stretch * -0.05,
      activeShift * 0.02,
      -activeShift * 0.032,
    ];
    let chestRot: [number, number, number] = [
      breath * 0.018 + stretch * -0.06,
      activeShift * 0.025,
      -activeShift * 0.038,
    ];
    let headRot: [number, number, number] = [
      Math.sin(t * 0.85) * 0.015 - stretch * 0.08 + headphoneGroove * 0.045,
      0,
      (profile?.headTilt ?? 0) +
        activeShift * 0.018 +
        Math.sin(t * 0.68) * 0.012 +
        stretch * Math.sin(fp * Math.PI * 2) * 0.2,
    ];

    let lUpperArm = [0.05, 0, 0.06 + breath * 0.012];
    let lLowerArm = [-0.24, 0, 0.04];
    let rUpperArm = [0.05, 0, -0.06 - breath * 0.012];
    let rLowerArm = [-0.24, 0, -0.04];
    // Fallback FK leg angles for procedural non-VRM rig
    let lUpperLeg = [-0.08 * (0.3 + unloadL), 0, 0.03];
    let lLowerLeg = [0.15 * (0.3 + unloadL), 0, 0];
    let rUpperLeg = [-0.08 * (0.3 + unloadR), 0, -0.03];
    let rLowerLeg = [0.15 * (0.3 + unloadR), 0, 0];
    const shoulderLift = (breath * 0.5 + 0.5) * 0.016 + shrug * 0.2;

    // Foot IK modifiers (offsets in root space, angles in radians)
    const baseToeOut = profile?.toeOut ?? 0.13;
    let heelLiftL = unloadL * 0.048 * L + stepArcL * 0.055 * L;
    let heelLiftR = unloadR * 0.048 * L + stepArcR * 0.055 * L;
    const tapAmt = fidgetToeTap + headphoneGroove * 0.55;
    const tapOnLeft = unloadL >= unloadR;
    let toeLiftPitchL = tapOnLeft ? -0.22 * tapAmt : 0;
    let toeLiftPitchR = !tapOnLeft ? -0.22 * tapAmt : 0;
    let footExtraXL = 0;
    let footExtraXR = 0;
    let footExtraYL = stepArcL * 0.05 * L;
    let footExtraYR = stepArcR * 0.05 * L;
    let footExtraZL = unloadL * 0.022 * L;
    let footExtraZR = unloadR * 0.022 * L;
    let footYawL = lx * baseToeOut;
    let footYawR = -lx * baseToeOut;
    let airborneTuck = 0;
    let airborneToePoint = 0;

    let lFingerCurl = 0.32;
    let lFingerSpread = 0.04;
    let rFingerCurl = 0.32;
    let rFingerSpread = 0.04;
    let typingPhase: number | null = null;

    // Mood baseline adjustments
    if (this.mood === "curious") {
      headRot[2] += 0.14;
      headRot[0] -= 0.05;
      hipsPos[2] += 0.018 * L;
    } else if (this.mood === "focused") {
      spineRot[0] += 0.06;
      headRot[0] += 0.06;
      hipsPos[1] -= 0.012 * L;
    } else if (this.mood === "sleepy") {
      headRot[0] += 0.14 + Math.sin(t * 0.8) * 0.04;
      spineRot[0] += 0.07;
      hipsPos[1] -= 0.022 * L;
      footYawL = -lx * 0.08;
      footYawR = lx * 0.08;
    } else if (this.mood === "hyped" || this.mood === "excited") {
      const pulse = Math.abs(Math.sin(t * 5.4));
      hipsPos[1] -= (1 - pulse) * 0.026 * L;
      heelLiftL += pulse * 0.022 * L;
      heelLiftR += pulse * 0.022 * L;
    } else if (this.mood === "playful") {
      hipsPos[1] -= Math.abs(Math.sin(t * 3.1)) * 0.012 * L;
    }

    // Expressive speaking gesture (alternating subtle hand/head emphasis)
    if (this.isSpeaking) {
      headRot[0] += Math.sin(t * 7.5) * 0.04;
      headRot[2] += Math.sin(t * 4.0) * 0.05;
      hipsPos[1] -= Math.abs(Math.sin(t * 4.6)) * 0.012 * L;
      lUpperArm[0] -= 0.2 + Math.sin(t * 4.6) * 0.08;
      lLowerArm[0] -= 0.44;
      rUpperArm[0] -= 0.08 + Math.cos(t * 3.8) * 0.05;
      rLowerArm[0] -= 0.16;
      lFingerCurl = 0.16;
      lFingerSpread = 0.12;
    }

    // Fallback FK arm posture & subtle prop-aware idle life before IK solves held grips
    if (a === null && this.prop !== "none") {
      if (this.prop === "laptop" || this.prop === "gamepad") {
        lUpperArm = [-0.45, -0.2, -0.15];
        lLowerArm = [-0.65, 0, -0.2];
        rUpperArm = [-0.45, 0.2, 0.15];
        rLowerArm = [-0.65, 0, 0.2];
        headRot[0] += 0.1 + Math.sin(t * 1.4) * 0.018;
        lFingerCurl = 0.5;
        rFingerCurl = 0.5;
        if (this.prop === "laptop" && Math.sin(t * 0.9) > 0.35) {
          typingPhase = t * 14;
        }
      } else if (this.prop === "book") {
        lUpperArm = [-0.5, -0.18, -0.1];
        lLowerArm = [-0.6, 0, -0.18];
        rUpperArm = [-0.5, 0.18, 0.1];
        rLowerArm = [-0.6, 0, 0.18];
        headRot[0] += 0.15;
        headRot[1] += Math.sin(t * 0.8) * 0.045;
        lFingerCurl = 0.45;
        rFingerCurl = 0.45;
      } else if (
        this.prop === "water_bottle" ||
        this.prop === "coffee" ||
        this.prop === "comb" ||
        this.prop === "magnifying_glass"
      ) {
        rUpperArm = [-0.4, 0.1, 0.1];
        rLowerArm = [-0.65, 0, 0.08];
        rFingerCurl = 0.85;
      }
    }

    // Active action overrides (full body + dynamic legs!)
    if (a === "jump") {
      const p = ae / ACTION_DURATIONS.jump;
      const crouch = smoothstep(p / 0.18) * (1 - smoothstep((p - 0.18) / 0.08));
      const air = clamp((p - 0.22) / 0.56, 0, 1);
      const arc = air > 0 && air < 1 ? Math.sin(air * Math.PI) : 0;
      const land = smoothstep((p - 0.78) / 0.07) * (1 - smoothstep((p - 0.86) / 0.14));
      const squash = Math.max(crouch, land * 0.78);

      rootY = arc * Math.min(0.36, 0.62 * L);
      hipsPos[1] = -(0.024 + squash * 0.16) * L;
      hipsPos[2] = -squash * 0.04 * L;
      spineRot[0] += squash * 0.22 - arc * 0.08;
      headRot[0] += squash * 0.12 - arc * 0.12;
      airborneTuck = arc * 0.13 * L;
      airborneToePoint = arc * 0.44;
      heelLiftL = arc * 0.04 * L;
      heelLiftR = arc * 0.04 * L;

      lUpperArm = [0.35 * crouch - 0.45 * arc, 0, -0.95 * arc + 0.12 * crouch];
      rUpperArm = [0.35 * crouch - 0.45 * arc, 0, 0.95 * arc - 0.12 * crouch];
      lUpperLeg = [-0.38 * arc - 0.5 * squash, 0, -0.05];
      lLowerLeg = [0.68 * arc + 0.9 * squash, 0, 0];
      rUpperLeg = [-0.38 * arc - 0.5 * squash, 0, 0.05];
      rLowerLeg = [0.68 * arc + 0.9 * squash, 0, 0];
      lFingerCurl = 0.1;
      rFingerCurl = 0.1;
    } else if (a === "wave") {
      headRot[2] = -0.14;
      hipsPos[1] -= 0.015 * L;
      rFingerCurl = 0.06;
      rFingerSpread = 0.16;
    } else if (a === "dance") {
      const beat = Math.sin(ae * 8);
      const bounce = Math.abs(beat);
      const step = Math.cos(ae * 4);
      const stepWave = Math.sin(ae * 4);
      hipsPos[0] = step * W * 0.46;
      hipsPos[1] = -(0.03 + bounce * 0.085) * L;
      hipsRot[2] = step * 0.13;
      hipsRot[1] = -step * 0.12;
      chestRot[1] = -step * 0.2;
      chestRot[2] = -step * 0.08;

      const liftL = Math.max(0, stepWave);
      const liftR = Math.max(0, -stepWave);
      footExtraYL += liftL * 0.065 * L;
      footExtraYR += liftR * 0.065 * L;
      footExtraZL += liftL * 0.055 * L;
      footExtraZR += liftR * 0.055 * L;
      footExtraXL += lx * liftL * 0.08 * W;
      footExtraXR -= lx * liftR * 0.08 * W;
      toeLiftPitchL = -liftL * 0.24;
      toeLiftPitchR = -liftR * 0.24;

      lUpperArm = [-0.7 + beat * 0.38, -0.2, -0.35];
      lLowerArm = [-0.85, 0, 0.2];
      rUpperArm = [-0.7 - beat * 0.38, 0.2, 0.35];
      rLowerArm = [-0.85, 0, -0.2];
      headRot[2] = step * 0.15;
      headRot[0] += bounce * 0.06;
    } else if (a === "spin") {
      const p = ae / ACTION_DURATIONS.spin;
      const crouch = envelope(p, 0.18);
      const hop = Math.sin(p * Math.PI);
      rootRotY = smoothstep(p) * Math.PI * 2;
      rootY = hop * Math.min(0.14, 0.26 * L);
      hipsPos[1] = -(0.025 + (1 - hop) * crouch * 0.07) * L;
      airborneTuck = hop * 0.05 * L;
      airborneToePoint = hop * 0.28;
      lUpperArm = [0, 0, -0.45];
      rUpperArm = [0, 0, 0.45];
    } else if (a === "sleep") {
      spineRot[0] = 0.22;
      hipsPos[1] = -(0.055 + Math.sin(t * 1.4) * 0.012) * L;
      footYawL = -lx * 0.11;
      footYawR = lx * 0.11;
      headRot = [0.35 + Math.sin(t * 1.4) * 0.04, 0.08, 0.12];
      lUpperArm = [0.15, 0, 0.08];
      rUpperArm = [0.15, 0, -0.08];
    } else if (a === "nod") {
      const nod = Math.abs(Math.sin(ae * 8));
      headRot[0] = 0.26 * nod;
      hipsPos[1] -= nod * 0.018 * L;
    } else if (a === "laugh") {
      const ch = Math.sin(ae * 14);
      const env = envelope(ae / ACTION_DURATIONS.laugh, 0.22);
      hipsPos[1] -= (0.03 + Math.abs(ch) * 0.038) * L * env;
      chestRot[0] = (-0.14 + ch * 0.08) * env;
      headRot[0] = (-0.2 + ch * 0.1) * env;
      lUpperArm = [-0.4, -0.3, 0.2];
      lLowerArm = [-0.9, 0, 0.25];
      rUpperArm = [-0.4, 0.3, -0.2];
      rLowerArm = [-0.9, 0, -0.25];
    } else if (a === "think") {
      const env = envelope(ae / ACTION_DURATIONS.think, 0.22);
      headRot = [-0.06 * env, 0.18 * env, 0.18 * env];
      hipsPos[1] -= 0.018 * L * env;
      footExtraZR += 0.045 * L * env;
      heelLiftR += 0.035 * L * env;
      lUpperArm = [-0.25, -0.2, 0.15];
      lLowerArm = [-0.65, 0, 0.25];
      rFingerCurl = 0.65;
    } else if (a === "surprised") {
      const p = ae / ACTION_DURATIONS.surprised;
      const env = Math.sin(p * Math.PI);
      const pop = p < 0.3 ? Math.sin((p / 0.3) * Math.PI) : 0;
      rootY = pop * Math.min(0.08, 0.15 * L);
      hipsPos[1] -= (1 - pop) * env * 0.065 * L;
      footExtraXL += lx * env * 0.09 * W;
      footExtraXR -= lx * env * 0.09 * W;
      chestRot[0] = -0.18 * env;
      headRot[0] = -0.15 * env;
      lUpperArm = [-0.75 * env, 0, -0.55 * env];
      rUpperArm = [-0.75 * env, 0, 0.55 * env];
      lFingerCurl = 0.05;
      lFingerSpread = 0.2;
      rFingerCurl = 0.05;
      rFingerSpread = 0.2;
    } else if (a === "celebrate") {
      const wave = Math.sin(ae * 7.2);
      const air = Math.max(0, wave);
      const crouch = Math.max(0, -wave);
      rootY = air * Math.min(0.18, 0.34 * L);
      hipsPos[1] = -(0.025 + crouch * 0.095) * L;
      airborneTuck = air * 0.07 * L;
      airborneToePoint = air * 0.34;
      footExtraXL += lx * air * 0.08 * W;
      footExtraXR -= lx * air * 0.08 * W;
      headRot[0] = -0.14;
      lFingerCurl = 0.1;
      rFingerCurl = 0.1;
    } else if (a === "type") {
      const tapL = Math.sin(ae * 18) * 0.1;
      const tapR = Math.cos(ae * 18) * 0.1;
      spineRot[0] = 0.11;
      headRot[0] = 0.16 + Math.sin(ae * 3.5) * 0.025;
      hipsPos[1] -= (0.02 + Math.abs(Math.sin(ae * 4.5)) * 0.01) * L;
      lUpperArm = [-0.6, -0.25, -0.15];
      lLowerArm = [-0.8 + tapL, 0, -0.2];
      rUpperArm = [-0.6, 0.25, 0.15];
      rLowerArm = [-0.8 + tapR, 0, 0.2];
      typingPhase = ae * 18;
    } else if (a === "brush_hair") {
      const stroke = Math.sin(ae * 6);
      const env = envelope(ae / ACTION_DURATIONS.brush_hair, 0.25);
      headRot[2] = (-0.14 + stroke * 0.07) * env;
      hipsPos[1] -= 0.015 * L * env;
      rFingerCurl = 0.85;
    } else if (a === "drink") {
      const sip = envelope(ae / ACTION_DURATIONS.drink, 0.28);
      // Tilt chin slightly forward/up nicely to meet the cup rim without burying into chest
      headRot[0] = 0.1 * sip;
      spineRot[0] -= 0.04 * sip;
      hipsPos[1] -= 0.015 * L * sip;
      rFingerCurl = 0.85;
    } else if (a === "read") {
      headRot[0] = 0.2 + Math.sin(ae * 2) * 0.035;
      headRot[1] = Math.sin(ae * 1.5) * 0.11;
      hipsPos[1] -= 0.018 * L;
      lFingerCurl = 0.5;
      rFingerCurl = 0.5;
    } else if (a === "inspect") {
      const env = envelope(ae / ACTION_DURATIONS.inspect, 0.25);
      spineRot[0] = 0.2 * env;
      hipsPos[1] -= 0.065 * L * env;
      hipsPos[2] += 0.04 * L * env;
      headRot = [0.06 * env, -0.12 * env, 0.1 * env];
      rFingerCurl = 0.85;
    } else if (a === "chill") {
      const groove = Math.sin(ae * 3.2);
      hipsPos[0] += groove * W * 0.12;
      hipsPos[1] -= (0.02 + Math.abs(groove) * 0.022) * L;
      hipsRot[2] += groove * 0.04;
      headRot[2] += Math.sin(ae * 1.8) * 0.09;
      headRot[0] += Math.abs(groove) * 0.05;
      toeLiftPitchR = -Math.max(0, groove) * 0.24;
      footExtraZR += 0.04 * L;
    }

    // Secondary spring-damper follow-through on head & Leaf Boy's sprout leaf
    const pelvisY = rootY + hipsPos[1];
    const pelvisX = hipsPos[0];
    if (dt > 1e-4) {
      if (!this.springInit) {
        this.lastPelvisY = pelvisY;
        this.lastPelvisX = pelvisX;
        this.springInit = true;
      }
      const velY = (pelvisY - this.lastPelvisY) / dt;
      const velX = (pelvisX - this.lastPelvisX) / dt;
      const accY = clamp((velY - this.lastVelY) / dt, -14, 14);
      const accX = clamp((velX - this.lastVelX) / dt, -10, 10);
      this.lastPelvisY = pelvisY;
      this.lastPelvisX = pelvisX;
      this.lastVelY = velY;
      this.lastVelX = velX;

      const bounceGain = profile?.bounce ?? 1.0;
      const k = 210;
      const damp = 13;
      this.headSpringPitchVel += (accY * 0.42 * bounceGain - k * this.headSpringPitch - damp * this.headSpringPitchVel) * dt;
      this.headSpringPitch = clamp(this.headSpringPitch + this.headSpringPitchVel * dt, -0.22, 0.22);
      this.headSpringRollVel += (-accX * 0.36 * bounceGain - k * this.headSpringRoll - damp * this.headSpringRollVel) * dt;
      this.headSpringRoll = clamp(this.headSpringRoll + this.headSpringRollVel * dt, -0.18, 0.18);
    }

    // Gaze chain: eyes lead, head & neck follow, chest joins in last.
    // Models without eye bones (like Leaf Boy!) turn their head slightly more responsively to show clear attention.
    const gaze = this.computeGaze(dt, a, held !== null);
    const headYawScale = this.hasEyeBones ? 0.62 : 0.72;
    const headPitchScale = this.hasEyeBones ? 0.55 : 0.65;
    const headFollowRate = this.hasEyeBones ? 6.0 : 7.0;
    this.headYaw += (gaze.x * MAX_GAZE_YAW * headYawScale - this.headYaw) * (1 - Math.exp(-dt * headFollowRate));
    this.headPitch += (-gaze.y * MAX_GAZE_PITCH * headPitchScale - this.headPitch) * (1 - Math.exp(-dt * headFollowRate));
    this.chestYaw += (gaze.x * MAX_GAZE_YAW * 0.16 - this.chestYaw) * (1 - Math.exp(-dt * 2.4));
    if (a !== "spin") {
      headRot[0] += this.headPitch + this.headSpringPitch;
      headRot[1] += this.headYaw;
      headRot[2] += this.headSpringRoll;
      chestRot[1] += this.chestYaw;
      hipsRot[1] += this.chestYaw * 0.3;
    }

    // Smooth lower-body trajectories before applying so Leg IK locks ankles onto the floor with zero lag/slip
    const lowerRate = 1 - Math.exp(-dt * 16);
    this.smoothRootY += (rootY - this.smoothRootY) * lowerRate;
    this.smoothHipPos.x += (hipsPos[0] - this.smoothHipPos.x) * lowerRate;
    this.smoothHipPos.y += (hipsPos[1] - this.smoothHipPos.y) * lowerRate;
    this.smoothHipPos.z += (hipsPos[2] - this.smoothHipPos.z) * lowerRate;
    this.smoothHipRot.x += (hipsRot[0] - this.smoothHipRot.x) * lowerRate;
    this.smoothHipRot.y += (hipsRot[1] - this.smoothHipRot.y) * lowerRate;
    this.smoothHipRot.z += (hipsRot[2] - this.smoothHipRot.z) * lowerRate;

    // Apply body transforms
    this.offsetPos(this.rig.root, 0, this.smoothRootY, 0, 1);
    this.rotateBone(this.rig.root, 0, rootRotY, 0, blend);
    this.offsetPos(b.hips, this.smoothHipPos.x, this.smoothHipPos.y, this.smoothHipPos.z, 1);
    this.rotateBone(b.hips, this.smoothHipRot.x, this.smoothHipRot.y, this.smoothHipRot.z, 1);
    this.rotateBone(b.spine, spineRot[0], spineRot[1], spineRot[2], blend);
    this.rotateBone(b.chest, chestRot[0], chestRot[1], chestRot[2], blend);
    if (b.neck) {
      this.rotateBone(b.neck, headRot[0] * 0.35, headRot[1] * 0.35, headRot[2] * 0.35, blend);
      this.rotateBone(b.head, headRot[0] * 0.65, headRot[1] * 0.65, headRot[2] * 0.65, blend);
    } else {
      this.rotateBone(b.head, headRot[0], headRot[1], headRot[2], blend);
    }
    this.rotateBone(b.leftShoulder, 0, 0, -shoulderLift, blend);
    this.rotateBone(b.rightShoulder, 0, 0, shoulderLift, blend);

    this.rotateBone(b.leftUpperArm, lUpperArm[0], lUpperArm[1], lUpperArm[2], blend);
    this.rotateBone(b.leftLowerArm, lLowerArm[0], lLowerArm[1], lLowerArm[2], blend);
    if (held?.left) this.resetBone(b.leftHand);
    else this.rotateBone(b.leftHand, 0, 0, 0, blend);
    this.rotateBone(b.rightUpperArm, rUpperArm[0], rUpperArm[1], rUpperArm[2], blend);
    this.rotateBone(b.rightLowerArm, rLowerArm[0], rLowerArm[1], rLowerArm[2], blend);
    if (held?.right) this.resetBone(b.rightHand);
    else this.rotateBone(b.rightHand, 0, 0, 0, blend);

    if (this.hasLegIk) {
      this.solveLegs(
        heelLiftL,
        heelLiftR,
        toeLiftPitchL,
        toeLiftPitchR,
        footExtraXL,
        footExtraXR,
        footExtraYL,
        footExtraYR,
        footExtraZL,
        footExtraZR,
        footYawL,
        footYawR,
        airborneTuck,
        airborneToePoint,
        unloadL,
        unloadR,
      );
    } else {
      this.rotateBone(b.leftUpperLeg, lUpperLeg[0], lUpperLeg[1], lUpperLeg[2], blend);
      this.rotateBone(b.leftLowerLeg, lLowerLeg[0], lLowerLeg[1], lLowerLeg[2], blend);
      this.rotateBone(b.rightUpperLeg, rUpperLeg[0], rUpperLeg[1], rUpperLeg[2], blend);
      this.rotateBone(b.rightLowerLeg, rLowerLeg[0], rLowerLeg[1], rLowerLeg[2], blend);
    }

    // Update prop position on chest, then solve held arms onto its grips.
    this.props?.setMod(this.carryMod(a, ae));
    this.rig.root.updateMatrixWorld(true);
    this.props?.update(dt);
    const grips = this.props?.currentGrips ?? null;
    if (held && grips) {
      lFingerCurl = held.left ? grips.curl : lFingerCurl;
      rFingerCurl = grips.curl;
      typingPhase = a === "type" ? ae * 18 : null;
      this.reachArms(grips, held);
    }

    // IK actions on free arms (wave, think, celebrate, jump, surprised, spin)
    if (a === "wave") this.waveArm(ae, held);
    else if (a === "think") this.thinkArm(ae, held);
    else if (a === "celebrate" && !held?.left) this.celebrateArms(ae, held);
    else if ((a === "jump" || a === "surprised" || a === "spin") && !held?.left) this.openActionArms(a, ae, held);

    // Finger & hand animation
    this.animateHand(b.leftFingers, 1, lFingerCurl, lFingerSpread, typingPhase, blend);
    this.animateHand(b.rightFingers, -1, rFingerCurl, rFingerSpread, typingPhase !== null ? typingPhase + 1.2 : null, blend);

    // Secondary motion on procedural braids & bag
    b.braids.forEach((braid, i) => {
      const lag = Math.sin(t * 2.5 + i * 0.6) * 0.05 + (this.smoothRootY > 0.05 ? -0.18 : 0);
      this.rotateBone(braid, lag, 0, Math.cos(t * 2.1 + i) * 0.04, Math.min(1, dt * 7));
    });
    if (b.bag) {
      this.rotateBone(b.bag, 0, 0, Math.sin(t * 2.2) * 0.02 + this.smoothRootY * 0.15, Math.min(1, dt * 8));
    }

    // Eyes, gaze, lip-sync & expressions
    this.updateFaceAndVrm(dt, t, breath);
    this.rig.vrm?.update(dt);
  }

  /**
   * Two-bone grounded leg IK: keeps feet planted on the ground plane during hip weight shifts,
   * flexes knees naturally, pivots heels over toes, and tracks step arcs & airborne jumps.
   */
  private solveLegs(
    heelLiftL: number,
    heelLiftR: number,
    toePitchL: number,
    toePitchR: number,
    extraXL: number,
    extraXR: number,
    extraYL: number,
    extraYR: number,
    extraZL: number,
    extraZR: number,
    yawL: number,
    yawR: number,
    airborneTuck: number,
    airborneToePoint: number,
    unloadL: number,
    unloadR: number,
  ): void {
    const b = this.rig.bones;
    if (!b.leftUpperLeg || !b.leftLowerLeg || !b.leftFoot || !b.rightUpperLeg || !b.rightLowerLeg || !b.rightFoot) {
      return;
    }

    // Reset leg chain to bind rest quaternions so analytical two-bone IK solves cleanly from current hip matrix
    this.resetBone(b.leftUpperLeg);
    this.resetBone(b.leftLowerLeg);
    this.resetBone(b.leftFoot);
    this.resetBone(b.leftToes);
    this.resetBone(b.rightUpperLeg);
    this.resetBone(b.rightLowerLeg);
    this.resetBone(b.rightFoot);
    this.resetBone(b.rightToes);
    this.rig.root.updateMatrixWorld(true);

    this.rig.root.getWorldQuaternion(rootQuat);
    const lx = this.leftSideX;
    const spread = (this.rig.profile?.stanceSpread ?? 0.1) * this.hipWidth * 0.5;
    const L = this.legLen;

    // Ground plane in root-local coordinates is y = -this.smoothRootY (since root is shifted up by smoothRootY).
    // While grounded (smoothRootY ~ 0), feet stay pinned at floor y = footHome.y - smoothRootY.
    // While airborne (smoothRootY > 0), feet rise with the body + airborneTuck.
    const groundCancelY = -this.smoothRootY + (this.smoothRootY > 0.002 ? this.smoothRootY + airborneTuck : 0);
    const airZ = -airborneTuck * 0.55;

    footTargetL.set(
      this.leftFootHome.x + lx * spread + this.leftStep.x + extraXL,
      this.leftFootHome.y + groundCancelY + heelLiftL + extraYL,
      this.leftFootHome.z + this.leftStep.z + extraZL + heelLiftL * 0.35 + airZ,
    );
    footTargetR.set(
      this.rightFootHome.x - lx * spread + this.rightStep.x + extraXR,
      this.rightFootHome.y + groundCancelY + heelLiftR + extraYR,
      this.rightFootHome.z + this.rightStep.z + extraZR + heelLiftR * 0.35 + airZ,
    );

    // Transform root-local foot targets to world space (accounting for root Y & spin rotation)
    this.rig.root.localToWorld(footTargetL);
    this.rig.root.localToWorld(footTargetR);

    // Knee poles point forward (+Z) with slight natural outward turnout (relaxed knee drifts subtly inward)
    kneePoleL.set(lx * (0.22 - unloadL * 0.1), 0.08, 1.0).applyQuaternion(rootQuat);
    kneePoleR.set(-lx * (0.22 - unloadR * 0.1), 0.08, 1.0).applyQuaternion(rootQuat);

    solveLimb({ upper: b.leftUpperLeg, lower: b.leftLowerLeg, end: b.leftFoot }, footTargetL, kneePoleL, 1);
    solveLimb({ upper: b.rightUpperLeg, lower: b.rightLowerLeg, end: b.rightFoot }, footTargetR, kneePoleR, 1);

    const pitchL = clamp((heelLiftL / Math.max(0.18, L * 0.3)) * 0.55 + toePitchL + airborneToePoint, -0.45, 0.65);
    const pitchR = clamp((heelLiftR / Math.max(0.18, L * 0.3)) * 0.55 + toePitchR + airborneToePoint, -0.45, 0.65);

    const restFootL = this.rig.restPoses.get(b.leftFoot)?.worldQuat;
    const restToesL = b.leftToes ? this.rig.restPoses.get(b.leftToes)?.worldQuat : undefined;
    if (restFootL) {
      orientFoot(b.leftFoot, b.leftToes, restFootL, restToesL, rootQuat, pitchL, yawL, 0, 1);
    }

    const restFootR = this.rig.restPoses.get(b.rightFoot)?.worldQuat;
    const restToesR = b.rightToes ? this.rig.restPoses.get(b.rightToes)?.worldQuat : undefined;
    if (restFootR) {
      orientFoot(b.rightFoot, b.rightToes, restFootR, restToesR, rootQuat, pitchR, yawR, 0, 1);
    }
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
    const reach = this.props?.reach ?? 0.45;
    const env = envelope(ae / ACTION_DURATIONS.wave, 0.2);
    const sway = Math.sin(ae * 10);
    this.rig.root.getWorldQuaternion(rootQuat);
    upper.getWorldPosition(waveTarget);
    waveOffset
      .set(side * (0.48 + sway * 0.13) * reach, (0.58 + Math.cos(ae * 10) * 0.04) * reach, 0.24 * reach)
      .applyQuaternion(rootQuat);
    waveTarget.add(waveOffset);
    wavePole.set(side * 0.35, -1, -0.15).applyQuaternion(rootQuat);
    solveArm({ upper, lower, hand }, waveTarget, wavePole, env);
  }

  /** Places the free hand thoughtfully under the character's measured chin using IK. */
  private thinkArm(ae: number, held: { left: boolean; right: boolean } | null): void {
    if (held?.left && held?.right) return;
    const b = this.rig.bones;
    const useRight = !held?.right;
    const upper = useRight ? b.rightUpperArm : b.leftUpperArm;
    const lower = useRight ? b.rightLowerArm : b.leftLowerArm;
    const hand = useRight ? b.rightHand : b.leftHand;
    if (!upper || !lower || !hand) return;
    const anat = this.rig.anatomy;
    const side = useRight ? this.rightX : -this.rightX;
    const env = envelope(ae / ACTION_DURATIONS.think, 0.24);
    const chinY = (anat?.mouthY ?? 1.1) - 0.04;
    const chinZ = (anat?.faceFrontZ ?? 0.2) + 0.015;
    thinkTarget.set(side * 0.04, chinY + this.smoothHipPos.y * 0.5, chinZ);
    this.rig.root.localToWorld(thinkTarget);
    this.rig.root.getWorldQuaternion(rootQuat);
    thinkPole.set(side * 0.45, -0.9, 0.2).applyQuaternion(rootQuat);
    solveArm({ upper, lower, hand }, thinkTarget, thinkPole, env);
  }

  /** Raises free arms enthusiastically during celebrate using IK so elbows and shoulders look natural on every VRM. */
  private celebrateArms(ae: number, held: { left: boolean; right: boolean } | null): void {
    const b = this.rig.bones;
    const reach = this.props?.reach ?? 0.45;
    const env = envelope(ae / ACTION_DURATIONS.celebrate, 0.18);
    const pump = Math.sin(ae * 11) * 0.1;
    this.rig.root.getWorldQuaternion(rootQuat);

    if (!held?.left && b.leftUpperArm && b.leftLowerArm && b.leftHand) {
      b.leftUpperArm.getWorldPosition(waveTarget);
      waveOffset.set(this.leftSideX * 0.42 * reach, (0.72 + pump) * reach, 0.22 * reach).applyQuaternion(rootQuat);
      waveTarget.add(waveOffset);
      wavePole.set(this.leftSideX * 0.4, -0.8, -0.2).applyQuaternion(rootQuat);
      solveArm({ upper: b.leftUpperArm, lower: b.leftLowerArm, hand: b.leftHand }, waveTarget, wavePole, env);
    }
    if (!held?.right && b.rightUpperArm && b.rightLowerArm && b.rightHand) {
      b.rightUpperArm.getWorldPosition(waveTarget);
      waveOffset.set(this.rightX * 0.42 * reach, (0.72 - pump) * reach, 0.22 * reach).applyQuaternion(rootQuat);
      waveTarget.add(waveOffset);
      wavePole.set(this.rightX * 0.4, -0.8, -0.2).applyQuaternion(rootQuat);
      solveArm({ upper: b.rightUpperArm, lower: b.rightLowerArm, hand: b.rightHand }, waveTarget, wavePole, env);
    }
  }

  /** Spreads free arms outward/upward cleanly via IK for jump, surprised and spin so they never cross the torso. */
  private openActionArms(
    action: "jump" | "surprised" | "spin",
    ae: number,
    held: { left: boolean; right: boolean } | null,
  ): void {
    const b = this.rig.bones;
    const reach = this.props?.reach ?? 0.45;
    this.rig.root.getWorldQuaternion(rootQuat);

    let outX = 0.55;
    let upY = 0.25;
    let fwdZ = 0.2;
    let weight = 0;

    if (action === "jump") {
      const p = ae / ACTION_DURATIONS.jump;
      const crouch = smoothstep(p / 0.18) * (1 - smoothstep((p - 0.18) / 0.08));
      const air = clamp((p - 0.22) / 0.56, 0, 1);
      const arc = air > 0 && air < 1 ? Math.sin(air * Math.PI) : 0;
      weight = Math.max(crouch * 0.75, arc);
      outX = 0.26 * crouch + 0.62 * arc;
      upY = -0.62 * crouch + 0.48 * arc;
      fwdZ = -0.2 * crouch + 0.24 * arc;
    } else if (action === "surprised") {
      const env = Math.sin((ae / ACTION_DURATIONS.surprised) * Math.PI);
      weight = env;
      outX = 0.52;
      upY = 0.22;
      fwdZ = 0.36;
    } else {
      const env = envelope(ae / ACTION_DURATIONS.spin, 0.2);
      weight = env;
      outX = 0.68;
      upY = -0.28;
      fwdZ = 0.14;
    }

    if (weight <= 0.01) return;

    if (!held?.left && b.leftUpperArm && b.leftLowerArm && b.leftHand) {
      b.leftUpperArm.getWorldPosition(waveTarget);
      waveOffset.set(this.leftSideX * outX * reach, upY * reach, fwdZ * reach).applyQuaternion(rootQuat);
      waveTarget.add(waveOffset);
      wavePole.set(this.leftSideX * 0.4, -0.85, -0.2).applyQuaternion(rootQuat);
      solveArm({ upper: b.leftUpperArm, lower: b.leftLowerArm, hand: b.leftHand }, waveTarget, wavePole, weight);
    }
    if (!held?.right && b.rightUpperArm && b.rightLowerArm && b.rightHand) {
      b.rightUpperArm.getWorldPosition(waveTarget);
      waveOffset.set(this.rightX * outX * reach, upY * reach, fwdZ * reach).applyQuaternion(rootQuat);
      waveTarget.add(waveOffset);
      wavePole.set(this.rightX * 0.4, -0.85, -0.2).applyQuaternion(rootQuat);
      solveArm({ upper: b.rightUpperArm, lower: b.rightLowerArm, hand: b.rightHand }, waveTarget, wavePole, weight);
    }
  }

  private reachArms(grips: HeldGrips, held: { left: boolean; right: boolean }): void {
    const b = this.rig.bones;
    this.rig.root.getWorldQuaternion(rootQuat);
    worldUp.set(0, 1, 0).applyQuaternion(rootQuat);
    const out = 0.55;
    poleR.set(this.rightX * out, -0.8, -0.5).applyQuaternion(rootQuat);
    poleL.set(-this.rightX * out, -0.8, -0.5).applyQuaternion(rootQuat);

    if (held.left && grips.left && b.leftUpperArm && b.leftLowerArm && b.leftHand) {
      solveArm({ upper: b.leftUpperArm, lower: b.leftLowerArm, hand: b.leftHand }, grips.left, poleL, grips.weight);
      twistHand(b.leftLowerArm, b.leftHand, this.leftSideX, grips.pronation, grips.wristPitch, worldUp, grips.weight);
    }
    if (held.right && grips.right && b.rightUpperArm && b.rightLowerArm && b.rightHand) {
      solveArm({ upper: b.rightUpperArm, lower: b.rightLowerArm, hand: b.rightHand }, grips.right, poleR, grips.weight);
      twistHand(b.rightLowerArm, b.rightHand, this.rightX, grips.pronation, grips.wristPitch, worldUp, grips.weight);
    }
  }

  /** How the current action moves the prop; the held hands follow it. */
  private carryMod(action: MascotAction | null, ae: number): CarryMod {
    const m = this.mod;
    m.pos[0] = m.pos[1] = m.pos[2] = 0;
    m.rot[0] = m.rot[1] = m.rot[2] = 0;
    m.action = action;
    m.actionElapsed = ae;
    m.actionEnv = 0;
    m.tapLeft = m.tapRight = 0;
    if (!action) {
      if (this.prop === "laptop" || this.prop === "book") m.rot[0] += Math.sin(this.elapsed * 0.9) * 0.015;
      return m;
    }
    const dur = ACTION_DURATIONS[action];
    const env = Number.isFinite(dur) ? envelope(ae / dur, 0.28) : 0;
    m.actionEnv = env;
    switch (action) {
      case "drink":
      case "brush_hair":
      case "inspect":
        // Handled via measured mouth/hair/eye anatomy in PropManager.placeContainer
        break;
      case "type":
        m.tapLeft = Math.max(0, Math.sin(ae * 18)) * 0.022;
        m.tapRight = Math.max(0, Math.cos(ae * 18)) * 0.022;
        break;
      case "read":
        m.pos[1] = 0.1 * env;
        m.pos[2] = 0.02 * env;
        m.rot[0] = -0.22 * env;
        break;
      case "celebrate":
        m.pos[1] = 0.72 * env;
        m.pos[2] = -0.05 * env;
        break;
      case "surprised":
        m.pos[1] = -0.06 * env;
        m.pos[2] = -0.08 * env;
        break;
      case "dance":
        m.pos[0] = Math.sin(ae * 4) * 0.07;
        m.pos[1] = Math.abs(Math.sin(ae * 8)) * 0.05;
        break;
      case "laugh":
        m.pos[1] = Math.abs(Math.sin(ae * 14)) * 0.035;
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
    const freshCursor = this.elapsed - this.lastCursorMoveAt < 2.5;
    if (action === "sleep") {
      tx = 0;
      ty = -0.5;
    } else if (this.isSpeaking || action === "wave" || this.elapsed < this.attendUntil) {
      tx = 0;
      ty = 0.05;
    } else if (!freshCursor && kind === "glance_down") {
      tx = 0.15;
      ty = -0.65 * envelope(fp, 0.3);
    } else if (!freshCursor && kind === "look_around") {
      tx = Math.sin(fp * Math.PI * 2) * 0.6;
      ty = 0.05;
    } else if (this.elapsed - this.cursorAt < CURSOR_ATTENTION) {
      tx = this.cursorX;
      ty = this.cursorY;
    } else if (holding && (this.prop === "laptop" || this.prop === "book" || this.prop === "gamepad")) {
      tx *= 0.3;
      ty = -0.42 + ty * 0.2;
    }

    this.nextSaccade -= dt;
    if (this.nextSaccade <= 0) {
      this.nextSaccade = rand(0.35, 1.6);
      this.saccadeX = (Math.random() - 0.5) * 0.08;
      this.saccadeY = (Math.random() - 0.5) * 0.06;
    }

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

  private updateFaceAndVrm(dt: number, t: number, breath: number): void {
    this.nextBlink -= dt;
    if (this.nextBlink <= 0 && this.blinkTimer <= 0) {
      this.blinkTimer = 0.16;
      this.nextBlink = Math.random() < 0.18 ? 0.3 : 2.4 + Math.random() * 2.8;
    }
    let blinkWeight = 0;
    let blinkRightWeight = 0;
    if (this.activeAction === "sleep") {
      blinkWeight = 1.0;
      blinkRightWeight = 1.0;
    } else if (this.blinkTimer > 0) {
      this.blinkTimer = Math.max(0, this.blinkTimer - dt);
      blinkWeight = 1 - Math.abs(this.blinkTimer - 0.08) / 0.08;
      const delayed = clamp(this.blinkTimer + 0.014, 0, 0.16);
      blinkRightWeight = 1 - Math.abs(delayed - 0.08) / 0.08;
    } else if (this.mood === "sleepy") {
      blinkWeight = 0.42;
      blinkRightWeight = 0.42;
    }

    const vrm = this.rig.vrm;
    if (vrm) {
      const exp = vrm.expressionManager;
      if (exp) {
        if (exp.getExpression("blink")) {
          exp.setValue("blink", blinkWeight);
          exp.setValue("blinkLeft", 0);
          exp.setValue("blinkRight", 0);
        } else {
          exp.setValue("blinkLeft", blinkWeight);
          exp.setValue("blinkRight", blinkRightWeight);
        }

        if (!this.hasEyeBones) {
          exp.setValue("lookLeft", Math.max(0, -this.gazeX * 0.7));
          exp.setValue("lookRight", Math.max(0, this.gazeX * 0.7));
          exp.setValue("lookUp", Math.max(0, this.gazeY * 0.7));
          exp.setValue("lookDown", Math.max(0, -this.gazeY * 0.7));
        }

        const effectiveBase = this.mood === "neutral" ? (this.rig.profile?.baseMood ?? "neutral") : this.mood;
        const activeMood =
          this.activeAction === "laugh" || this.activeAction === "celebrate"
            ? "excited"
            : this.activeAction === "surprised"
              ? "curious"
              : effectiveBase;

        const idleSmile = clamp((this.rig.profile?.idleSmile ?? 0.28) + breath * 0.04, 0, 0.85);
        // In VRM 0.x -> 1.0 migration, `relaxed` maps to VRM `fun` (warm open-eyed smile, e.g. Leaf Boy's `Happy`),
        // while `happy` maps to VRM `joy` (big beaming/closed-eye laugh).
        const joyVal =
          activeMood === "excited" || activeMood === "hyped" ? 0.9 : this.mood === "happy" ? 0.35 : 0;
        const smileVal =
          activeMood === "excited" || activeMood === "hyped"
            ? 0.25
            : activeMood === "happy"
              ? 0.72
              : activeMood === "playful"
                ? Math.max(0.55, idleSmile)
                : activeMood === "sleepy"
                  ? 0.45
                  : activeMood === "focused"
                    ? idleSmile * 0.4
                    : idleSmile;

        exp.setValue("happy", joyVal);
        exp.setValue("relaxed", smileVal);
        exp.setValue("angry", activeMood === "focused" ? 0.2 : 0);
        exp.setValue("surprised", this.activeAction === "surprised" ? 0.65 : activeMood === "curious" ? 0.35 : 0);

        for (const v of VOWELS) exp.setValue(v, 0);
        if (this.isSpeaking) {
          const syllable = Math.floor(t * 9) % VOWELS.length;
          const amp = 0.35 + Math.abs(Math.sin(t * 14)) * 0.55;
          exp.setValue(VOWELS[syllable], amp);
        }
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

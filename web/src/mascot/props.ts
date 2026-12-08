import * as THREE from "three";
import type { MascotAction, MascotProp } from "../shared/types";
import type { MascotRig } from "./rig";

interface SparkleParticle {
  mesh: THREE.Mesh;
  vel: THREE.Vector3;
  age: number;
  life: number;
}

function buildLaptop(): THREE.Group {
  const g = new THREE.Group();
  const baseMat = new THREE.MeshToonMaterial({ color: 0x3b4252 });
  const screenMat = new THREE.MeshBasicMaterial({ color: 0x38bdf8 });
  const keysMat = new THREE.MeshToonMaterial({ color: 0x1e293b });

  const base = new THREE.Mesh(new THREE.BoxGeometry(0.35, 0.022, 0.185), baseMat);
  g.add(base);

  const keys = new THREE.Mesh(new THREE.BoxGeometry(0.3, 0.008, 0.12), keysMat);
  keys.position.set(0, 0.014, 0.012);
  g.add(keys);

  const lid = new THREE.Group();
  lid.position.set(0, 0.011, -0.085);
  // Realism fix: ~106 deg open laptop hinge instead of laying flat backward into the chest.
  lid.rotation.x = -0.3;
  const lidBack = new THREE.Mesh(new THREE.BoxGeometry(0.35, 0.22, 0.018), baseMat);
  lidBack.position.set(0, 0.11, 0);
  lid.add(lidBack);

  const screen = new THREE.Mesh(new THREE.PlaneGeometry(0.315, 0.185), screenMat);
  screen.position.set(0, 0.11, 0.011);
  lid.add(screen);
  g.add(lid);

  g.position.set(0, -0.02, 0.01);
  g.rotation.x = 0.2;
  g.scale.setScalar(1.25);
  return g;
}

function buildComb(): THREE.Group {
  const g = new THREE.Group();
  const mat = new THREE.MeshToonMaterial({ color: 0x2dd4bf });
  const handle = new THREE.Mesh(new THREE.BoxGeometry(0.032, 0.15, 0.015), mat);
  g.add(handle);
  const spine = new THREE.Mesh(new THREE.BoxGeometry(0.036, 0.16, 0.017), mat);
  spine.position.set(0.018, 0.115, 0);
  g.add(spine);
  for (let i = 0; i < 6; i++) {
    const tooth = new THREE.Mesh(new THREE.BoxGeometry(0.06, 0.011, 0.011), mat);
    tooth.position.set(-0.024, 0.05 + i * 0.025, 0);
    g.add(tooth);
  }
  g.rotation.z = 0.18;
  g.scale.setScalar(1.65);
  return g;
}

function buildWaterBottle(): THREE.Group {
  const g = new THREE.Group();
  const bottleMat = new THREE.MeshToonMaterial({ color: 0x38bdf8, transparent: true, opacity: 0.85 });
  const capMat = new THREE.MeshToonMaterial({ color: 0xe2e8f0 });
  const body = new THREE.Mesh(new THREE.CylinderGeometry(0.048, 0.05, 0.18, 12), bottleMat);
  body.position.set(0, 0.035, 0);
  g.add(body);
  const neck = new THREE.Mesh(new THREE.CylinderGeometry(0.024, 0.044, 0.04, 12), bottleMat);
  neck.position.set(0, 0.145, 0);
  g.add(neck);
  const cap = new THREE.Mesh(new THREE.CylinderGeometry(0.026, 0.026, 0.028, 12), capMat);
  cap.position.set(0, 0.178, 0);
  g.add(cap);
  g.scale.setScalar(1.7);
  return g;
}

function buildCoffee(): THREE.Group {
  const g = new THREE.Group();
  const cupMat = new THREE.MeshToonMaterial({ color: 0xfef3c7 });
  const coffeeMat = new THREE.MeshBasicMaterial({ color: 0x451a03 });
  const cup = new THREE.Mesh(new THREE.CylinderGeometry(0.054, 0.045, 0.12, 12), cupMat);
  cup.position.set(0, 0.02, 0);
  g.add(cup);
  const liquid = new THREE.Mesh(new THREE.CylinderGeometry(0.048, 0.048, 0.01, 12), coffeeMat);
  liquid.position.set(0, 0.076, 0);
  g.add(liquid);
  const handle = new THREE.Mesh(new THREE.TorusGeometry(0.034, 0.009, 6, 12, Math.PI), cupMat);
  handle.rotation.z = -Math.PI / 2;
  handle.position.set(0.052, 0.02, 0);
  g.add(handle);
  g.scale.setScalar(1.7);
  return g;
}

function buildBook(): THREE.Group {
  const g = new THREE.Group();
  const coverMat = new THREE.MeshToonMaterial({ color: 0x8b5cf6 });
  const pageMat = new THREE.MeshToonMaterial({ color: 0xf8fafc });
  const leftCover = new THREE.Mesh(new THREE.BoxGeometry(0.15, 0.015, 0.2), coverMat);
  leftCover.position.set(-0.075, 0, 0);
  leftCover.rotation.z = 0.24;
  g.add(leftCover);
  const rightCover = new THREE.Mesh(new THREE.BoxGeometry(0.15, 0.015, 0.2), coverMat);
  rightCover.position.set(0.075, 0, 0);
  rightCover.rotation.z = -0.24;
  g.add(rightCover);
  const leftPage = new THREE.Mesh(new THREE.BoxGeometry(0.135, 0.02, 0.185), pageMat);
  leftPage.position.set(-0.07, 0.014, 0);
  leftPage.rotation.z = 0.24;
  g.add(leftPage);
  const rightPage = new THREE.Mesh(new THREE.BoxGeometry(0.135, 0.02, 0.185), pageMat);
  rightPage.position.set(0.07, 0.014, 0);
  rightPage.rotation.z = -0.24;
  g.add(rightPage);
  g.rotation.x = 0.35;
  g.scale.setScalar(1.45);
  return g;
}

function buildMagnifyingGlass(): THREE.Group {
  const g = new THREE.Group();
  const rimMat = new THREE.MeshToonMaterial({ color: 0xd97706 });
  const handleMat = new THREE.MeshToonMaterial({ color: 0x78350f });
  const lensMat = new THREE.MeshBasicMaterial({ color: 0x7dd3fc, transparent: true, opacity: 0.45 });
  const handle = new THREE.Mesh(new THREE.CylinderGeometry(0.015, 0.019, 0.15, 8), handleMat);
  handle.position.set(0, -0.02, 0);
  g.add(handle);
  const rim = new THREE.Mesh(new THREE.TorusGeometry(0.072, 0.013, 8, 18), rimMat);
  rim.position.set(0, 0.115, 0);
  g.add(rim);
  const lens = new THREE.Mesh(new THREE.CircleGeometry(0.067, 16), lensMat);
  lens.position.set(0, 0.115, 0);
  g.add(lens);
  g.scale.setScalar(1.7);
  return g;
}

function buildGamepad(): THREE.Group {
  const g = new THREE.Group();
  const bodyMat = new THREE.MeshToonMaterial({ color: 0x334155 });
  const btnMat = new THREE.MeshBasicMaterial({ color: 0x4ade80 });
  const body = new THREE.Mesh(new THREE.BoxGeometry(0.23, 0.066, 0.115), bodyMat);
  g.add(body);
  for (const s of [-1, 1]) {
    const grip = new THREE.Mesh(new THREE.CylinderGeometry(0.033, 0.026, 0.105, 8), bodyMat);
    grip.position.set(s * 0.095, -0.034, 0.02);
    grip.rotation.z = s * 0.35;
    g.add(grip);
  }
  const btn = new THREE.Mesh(new THREE.SphereGeometry(0.015, 8, 8), btnMat);
  btn.position.set(0.068, 0.038, 0.01);
  g.add(btn);
  g.rotation.x = 0.35;
  g.scale.setScalar(1.45);
  return g;
}

function buildHeadphones(): THREE.Group {
  const g = new THREE.Group();
  const bandMat = new THREE.MeshToonMaterial({ color: 0x1e293b });
  const accentMat = new THREE.MeshBasicMaterial({ color: 0x22d3ee });
  const band = new THREE.Mesh(new THREE.TorusGeometry(0.26, 0.026, 8, 20, Math.PI), bandMat);
  band.position.set(0, 0.01, 0);
  g.add(band);
  for (const s of [-1, 1]) {
    const cup = new THREE.Mesh(new THREE.CylinderGeometry(0.076, 0.076, 0.048, 12), bandMat);
    cup.rotation.z = Math.PI / 2;
    cup.position.set(s * 0.268, -0.03, 0);
    g.add(cup);
    const ring = new THREE.Mesh(new THREE.TorusGeometry(0.048, 0.01, 6, 14), accentMat);
    ring.rotation.y = Math.PI / 2;
    ring.position.set(s * 0.295, -0.03, 0);
    g.add(ring);
  }
  return g;
}

type Vec3 = [number, number, number];

interface CarrySpec {
  hands: "both" | "right";
  /** Preferred offset in arm lengths from the shoulder midpoint; x is toward the character's right. */
  anchor: Vec3;
  rot: Vec3;
  /** Backmost mesh extent from prop origin (at scale 1), used to guarantee chest clearance. */
  backDepth: number;
  /** Wrist grip offsets in unscaled prop metres (x toward character's right). */
  grips: { left?: Vec3; right?: Vec3 };
  curl: number;
  /** Forearm twist in radians (+ = palms down onto keys, - = palms up under book). */
  pronation: number;
  /** Wrist pitch in radians (+ = fingertips slightly lifted). */
  wristPitch: number;
}

interface PropSpec {
  build: () => THREE.Group;
  socket: "carry" | "head";
  carry?: CarrySpec;
}

const SPECS: Record<Exclude<MascotProp, "none">, PropSpec> = {
  laptop: {
    build: buildLaptop,
    socket: "carry",
    carry: {
      hands: "both",
      anchor: [0, -0.48, 0.58],
      rot: [0, 0, 0],
      backDepth: 0.135,
      grips: { left: [-0.13, 0.025, 0.04], right: [0.13, 0.025, 0.04] },
      curl: 0.38,
      pronation: -0.78,
      wristPitch: 0.14,
    },
  },
  book: {
    build: buildBook,
    socket: "carry",
    carry: {
      hands: "both",
      anchor: [0, -0.42, 0.54],
      rot: [-0.15, 0, 0],
      backDepth: 0.12,
      grips: { left: [-0.175, -0.015, 0.055], right: [0.175, -0.015, 0.055] },
      curl: 0.48,
      pronation: -0.62,
      wristPitch: 0.08,
    },
  },
  gamepad: {
    build: buildGamepad,
    socket: "carry",
    carry: {
      hands: "both",
      anchor: [0, -0.46, 0.54],
      rot: [-0.08, 0, 0],
      backDepth: 0.09,
      grips: { left: [-0.145, -0.05, 0.05], right: [0.145, -0.05, 0.05] },
      curl: 0.68,
      pronation: 0.22,
      wristPitch: 0.1,
    },
  },
  coffee: {
    build: buildCoffee,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.32, -0.46, 0.5],
      rot: [0, 0, 0],
      backDepth: 0.08,
      grips: { right: [0.03, -0.03, -0.055] },
      curl: 0.85,
      pronation: 0.05,
      wristPitch: 0.05,
    },
  },
  water_bottle: {
    build: buildWaterBottle,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.32, -0.46, 0.5],
      rot: [0, 0, 0],
      backDepth: 0.08,
      grips: { right: [0.01, -0.03, -0.055] },
      curl: 0.85,
      pronation: 0.05,
      wristPitch: 0.05,
    },
  },
  comb: {
    build: buildComb,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.34, -0.42, 0.48],
      rot: [0, 0, 0],
      backDepth: 0.06,
      grips: { right: [0.01, -0.055, -0.045] },
      curl: 0.82,
      pronation: 0.08,
      wristPitch: 0,
    },
  },
  magnifying_glass: {
    build: buildMagnifyingGlass,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.34, -0.4, 0.5],
      rot: [0, 0, 0],
      backDepth: 0.06,
      grips: { right: [0.01, -0.075, -0.045] },
      curl: 0.82,
      pronation: 0.08,
      wristPitch: 0,
    },
  },
  headphones: { build: buildHeadphones, socket: "head" },
};

/** How the current action moves a carried prop, in arm lengths and radians (x toward the character's right). */
export interface CarryMod {
  pos: Vec3;
  rot: Vec3;
  /** Optional anatomy-aware target override (drink, brush_hair, inspect). */
  action: MascotAction | null;
  actionElapsed: number;
  actionEnv: number;
  /** Extra wrist height per hand, in metres, for typing. */
  tapLeft: number;
  tapRight: number;
}

export interface HeldGrips {
  left?: THREE.Vector3;
  right?: THREE.Vector3;
  weight: number;
  curl: number;
  pronation: number;
  wristPitch: number;
}

const EQUIP_SECS = 0.75;
const tmpA = new THREE.Vector3();
const tmpB = new THREE.Vector3();
const tmpQ = new THREE.Quaternion();

export const NO_MOD: CarryMod = {
  pos: [0, 0, 0],
  rot: [0, 0, 0],
  action: null,
  actionElapsed: 0,
  actionEnv: 0,
  tapLeft: 0,
  tapRight: 0,
};

export class PropManager {
  private current: MascotProp = "none";
  private activeMesh: THREE.Group | null = null;
  private activeParent: THREE.Object3D | null = null;
  private spec: PropSpec | null = null;
  private popProgress = 1;
  private equip = 1;
  private targetScale = 1;
  private particles: SparkleParticle[] = [];
  private particleGroup = new THREE.Group();
  private sparkleGeo = new THREE.OctahedronGeometry(0.032, 0);
  private sparkleMat = new THREE.MeshBasicMaterial({ color: 0xa7f3d0, transparent: true, opacity: 0.95 });

  private carry = new THREE.Object3D();
  private armLen = 0.5;
  private shoulderHalfSpan = 0.15;
  private chestClearZ = 0.14;
  private faceClearZ = 0.22;
  private mouthRelY = 0.14;
  private eyeRelY = 0.22;
  private headHalfWidth = 0.22;
  private rightX = -1;
  private lag = new THREE.Vector3();
  private lastAnchor = new THREE.Vector3();
  private hasLast = false;
  private mod: CarryMod = NO_MOD;
  private grips: HeldGrips | null = null;
  private readonly carryReady: boolean;

  constructor(private rig: MascotRig) {
    this.rig.root.add(this.particleGroup);
    this.carryReady = this.mountCarry();
  }

  /** Builds a frame that follows the chest, placed relative to the shoulders and measured anatomy. */
  private mountCarry(): boolean {
    const b = this.rig.bones;
    const parent = b.chest ?? b.spine;
    if (!this.rig.vrm || !parent || !b.leftUpperArm || !b.rightUpperArm || !b.leftLowerArm || !b.rightLowerArm) {
      return false;
    }
    if (!b.leftHand || !b.rightHand) return false;
    this.rig.root.updateMatrixWorld(true);
    const pos = (o: THREE.Object3D) => this.rig.root.worldToLocal(o.getWorldPosition(new THREE.Vector3()));
    const ls = pos(b.leftUpperArm);
    const rs = pos(b.rightUpperArm);
    const arm = (u: THREE.Object3D, l: THREE.Object3D, h: THREE.Object3D) =>
      pos(u).distanceTo(pos(l)) + pos(l).distanceTo(pos(h));
    this.armLen =
      this.rig.anatomy?.armLen ??
      (arm(b.leftUpperArm, b.leftLowerArm, b.leftHand) + arm(b.rightUpperArm, b.rightLowerArm, b.rightHand)) / 2;
    this.rightX = rs.x >= ls.x ? 1 : -1;
    this.shoulderHalfSpan = Math.abs(rs.x - ls.x) * 0.5;

    const mid = ls.clone().add(rs).multiplyScalar(0.5);
    const anat = this.rig.anatomy;
    if (anat) {
      this.chestClearZ = Math.max(0.08, anat.chestFrontZ - mid.z);
      this.faceClearZ = Math.max(0.1, anat.faceFrontZ - mid.z);
      this.mouthRelY = anat.mouthY - mid.y;
      this.eyeRelY = anat.eyeY - mid.y;
      this.headHalfWidth = anat.headHalfWidth;
    }

    const worldScale = parent.getWorldScale(new THREE.Vector3()).x || 1;
    parent.getWorldQuaternion(tmpQ);
    this.carry.quaternion.copy(tmpQ).invert();
    this.carry.scale.setScalar(1 / worldScale);
    this.carry.position.copy(parent.worldToLocal(this.rig.root.localToWorld(mid.clone())));
    parent.add(this.carry);
    return true;
  }

  get prop(): MascotProp {
    return this.current;
  }

  get reach(): number {
    return this.armLen;
  }

  /** Which arms the held prop needs; `null` when nothing is held with hands. */
  get held(): { left: boolean; right: boolean } | null {
    const c = this.spec?.carry;
    if (!c || !this.carryReady || !this.activeMesh) return null;
    return { left: c.hands === "both", right: true };
  }

  get currentGrips(): HeldGrips | null {
    return this.grips;
  }

  setMod(mod: CarryMod): void {
    this.mod = mod;
  }

  private computePropScale(prop: Exclude<MascotProp, "none">): number {
    const prof = this.rig.profile;
    if (prop === "headphones") {
      return THREE.MathUtils.clamp((this.headHalfWidth / 0.275) * (prof?.headphoneScale ?? 1), 0.62, 1.95);
    }
    const base = THREE.MathUtils.clamp(0.48 + this.armLen * 0.92, 0.74, 1.04);
    return base * (prof?.propScale ?? 1);
  }

  setProp(next: MascotProp): void {
    if (next === this.current) return;
    this.clearCurrent();
    this.current = next;
    this.grips = null;
    this.hasLast = false;
    this.lag.set(0, 0, 0);
    if (next === "none") {
      this.spec = null;
      this.spawnSparkles(this.rig.chestSocket, 8);
      return;
    }
    const spec = SPECS[next];
    this.spec = spec;
    this.targetScale = this.computePropScale(next);
    const parent =
      spec.socket === "head"
        ? this.rig.headSocket
        : this.carryReady && spec.carry
          ? this.carry
          : spec.carry?.hands === "right"
            ? this.rig.rightHandSocket
            : this.rig.chestSocket;
    const container = new THREE.Group();
    container.add(spec.build());
    container.scale.setScalar(0.01);
    parent.add(container);
    this.activeMesh = container;
    this.activeParent = parent;
    this.popProgress = 0;
    this.equip = 0;
    this.placeContainer();
    this.spawnSparkles(parent, 14);
  }

  private clearCurrent(): void {
    if (this.activeMesh && this.activeParent) {
      this.activeParent.remove(this.activeMesh);
      this.activeMesh.traverse((o) => {
        if ((o as THREE.Mesh).isMesh) {
          const m = o as THREE.Mesh;
          m.geometry?.dispose();
          if (Array.isArray(m.material)) m.material.forEach((mt) => mt.dispose());
          else m.material?.dispose();
        }
      });
    }
    this.activeMesh = null;
    this.activeParent = null;
  }

  private spawnSparkles(target: THREE.Object3D, count: number): void {
    const worldPos = new THREE.Vector3();
    target.getWorldPosition(worldPos);
    this.rig.root.worldToLocal(worldPos);

    for (let i = 0; i < count; i++) {
      const mesh = new THREE.Mesh(this.sparkleGeo, this.sparkleMat.clone());
      mesh.position.copy(worldPos);
      const angle = (i / count) * Math.PI * 2;
      const up = (Math.random() - 0.2) * 0.9;
      const speed = 0.55 + Math.random() * 0.55;
      const vel = new THREE.Vector3(Math.cos(angle) * speed, up, Math.sin(angle) * speed);
      this.particleGroup.add(mesh);
      this.particles.push({ mesh, vel, age: 0, life: 0.45 + Math.random() * 0.25 });
    }
  }

  /**
   * Positions the prop in the carry frame using measured chest/face clearance and arm reach,
   * so neither short-armed chibis (Leaf Boy) nor bulky models clip or over-extend.
   */
  private placeContainer(): void {
    const c = this.spec?.carry;
    if (!this.activeMesh || !c || this.activeParent !== this.carry) return;
    const L = Math.min(this.armLen, 0.62);
    const S = this.targetScale;
    const rx = this.rightX;
    const rise = 1 - easeOutBack(this.equip);

    // Base carry anchor in metres from shoulder midpoint
    let px = c.anchor[0] * L;
    let py = THREE.MathUtils.clamp(c.anchor[1] * L, -0.3, -0.14);
    const minChestZ = this.chestClearZ + c.backDepth * S + 0.014;
    let pz = Math.max(c.anchor[2] * L, minChestZ);

    // Keep the wrist grip comfortably inside arm reach while strictly respecting torso front clearance.
    const gripRef = c.grips.right ?? c.grips.left ?? [0, 0, 0];
    const gripDx = px + gripRef[0] * S - this.shoulderHalfSpan;
    const gripDy = py + gripRef[1] * S;
    const maxBudgetSq = Math.pow(this.armLen * 0.9, 2) - gripDx * gripDx - gripDy * gripDy;
    if (maxBudgetSq > 0.004) {
      const maxWristZ = Math.sqrt(maxBudgetSq);
      const maxPropZ = maxWristZ - gripRef[2] * S;
      pz = Math.max(minChestZ, Math.min(pz, maxPropZ));
    }

    let rxRot = c.rot[0];
    let ryRot = c.rot[1];
    let rzRot = c.rot[2];

    // Anatomy-targeted prop actions (drink to lips, comb to hair, magnifying glass to eye)
    const env = this.mod.actionEnv;
    const ae = this.mod.actionElapsed;
    if (env > 0.001 && this.mod.action === "drink") {
      const drinkX = 0.03;
      const drinkY = this.mouthRelY - 0.05 * S;
      const drinkZ = Math.min(this.faceClearZ + 0.055 * S, this.armLen * 0.92 + 0.05 * S);
      px = THREE.MathUtils.lerp(px, drinkX, env);
      py = THREE.MathUtils.lerp(py, drinkY, env);
      pz = THREE.MathUtils.lerp(pz, drinkZ, env);
      rxRot += -0.82 * env;
    } else if (env > 0.001 && this.mod.action === "brush_hair") {
      const stroke = Math.sin(ae * 6);
      const hairX = Math.max(0.12, this.headHalfWidth * 0.68) + stroke * 0.02;
      const hairY = this.eyeRelY + 0.08 + stroke * 0.045;
      const hairZ = Math.min(this.faceClearZ * 0.55, this.armLen * 0.78);
      px = THREE.MathUtils.lerp(px, hairX, env);
      py = THREE.MathUtils.lerp(py, hairY, env);
      pz = THREE.MathUtils.lerp(pz, hairZ, env);
      rzRot += (-0.55 + stroke * 0.18) * env;
    } else if (env > 0.001 && this.mod.action === "inspect") {
      const lensX = Math.max(0.06, this.headHalfWidth * 0.28);
      const lensY = this.eyeRelY - 0.16 * S;
      const lensZ = Math.min(this.faceClearZ + 0.055 * S, this.armLen * 0.88 + 0.04 * S);
      px = THREE.MathUtils.lerp(px, lensX, env);
      py = THREE.MathUtils.lerp(py, lensY, env);
      pz = THREE.MathUtils.lerp(pz, lensZ, env);
      ryRot += Math.sin(ae * 2.6) * 0.18 * env;
    } else {
      px += this.mod.pos[0] * L;
      py += this.mod.pos[1] * L;
      pz += this.mod.pos[2] * L;
      rxRot += this.mod.rot[0];
      ryRot += this.mod.rot[1];
      rzRot += this.mod.rot[2];
    }

    this.activeMesh.position.set(
      px * rx + this.lag.x,
      py - rise * 0.45 * L + this.lag.y,
      pz - rise * 0.16 * L + this.lag.z,
    );
    this.activeMesh.rotation.set(
      rxRot + this.lag.z * 2.0,
      ryRot * rx,
      rzRot * rx - this.lag.x * 2.0,
    );
  }

  update(dt: number): void {
    if (this.activeMesh) {
      if (this.popProgress < 1) {
        this.popProgress = Math.min(1, this.popProgress + dt * 3.8);
        const t = this.popProgress;
        const curve = t < 0.7 ? (t / 0.7) * 1.15 : 1.15 - ((t - 0.7) / 0.3) * 0.15;
        this.activeMesh.scale.setScalar(Math.max(0.01, curve * this.targetScale));
      } else {
        this.activeMesh.scale.setScalar(this.targetScale);
      }
    }
    this.updateParticles(dt);
    this.updateCarry(dt);
  }

  private updateParticles(dt: number): void {
    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.age += dt;
      if (p.age >= p.life) {
        this.particleGroup.remove(p.mesh);
        (p.mesh.material as THREE.Material).dispose();
        this.particles.splice(i, 1);
        continue;
      }
      p.mesh.position.addScaledVector(p.vel, dt);
      p.mesh.rotation.x += dt * 6;
      p.mesh.rotation.y += dt * 7;
      const ratio = 1 - p.age / p.life;
      p.mesh.scale.setScalar(ratio);
      (p.mesh.material as THREE.MeshBasicMaterial).opacity = ratio;
    }
  }

  /** Runs after the body pose is set: lags the prop behind the chest and computes world wrist grips. */
  private updateCarry(dt: number): void {
    const c = this.spec?.carry;
    if (!this.activeMesh || !c || this.activeParent !== this.carry || dt <= 0) {
      this.grips = null;
      return;
    }
    this.equip = Math.min(1, this.equip + dt / EQUIP_SECS);

    this.carry.updateWorldMatrix(true, false);
    this.carry.getWorldPosition(tmpA);
    if (this.hasLast) {
      tmpB.subVectors(tmpA, this.lastAnchor).divideScalar(dt);
      tmpB.clampLength(0, 4).multiplyScalar(-0.026);
      this.carry.getWorldQuaternion(tmpQ).invert();
      tmpB.applyQuaternion(tmpQ).clampLength(0, 0.06);
      this.lag.lerp(tmpB, 1 - Math.exp(-dt * 12));
    }
    this.lastAnchor.copy(tmpA);
    this.hasLast = true;

    this.placeContainer();
    this.activeMesh.updateMatrixWorld(true);

    const rx = this.rightX;
    // localToWorld on activeMesh automatically scales grips by activeMesh.scale (targetScale)
    const invPop = this.activeMesh.scale.x > 0.05 ? this.targetScale / this.activeMesh.scale.x : 1;
    const wrist = (g: Vec3, tap: number) =>
      this.activeMesh!.localToWorld(new THREE.Vector3(g[0] * rx * invPop, (g[1] + tap) * invPop, g[2] * invPop));
    const weight = smooth01(this.equip * 1.6 - 0.12);
    this.grips = {
      left: c.grips.left ? wrist(c.grips.left, this.mod.tapLeft) : undefined,
      right: c.grips.right ? wrist(c.grips.right, this.mod.tapRight) : undefined,
      weight,
      curl: c.curl,
      pronation: c.pronation,
      wristPitch: c.wristPitch,
    };
  }

  dispose(): void {
    this.clearCurrent();
    this.carry.parent?.remove(this.carry);
    for (const p of this.particles) {
      this.particleGroup.remove(p.mesh);
      (p.mesh.material as THREE.Material).dispose();
    }
    this.particles = [];
    this.sparkleGeo.dispose();
    this.sparkleMat.dispose();
  }
}

function smooth01(x: number): number {
  const t = Math.min(1, Math.max(0, x));
  return t * t * (3 - 2 * t);
}

function easeOutBack(t: number): number {
  const c1 = 1.35;
  const c3 = c1 + 1;
  const x = Math.min(1, Math.max(0, t)) - 1;
  return 1 + c3 * x * x * x + c1 * x * x;
}

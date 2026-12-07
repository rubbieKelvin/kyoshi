import * as THREE from "three";
import type { MascotProp } from "../shared/types";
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

  const base = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.025, 0.28), baseMat);
  g.add(base);

  const keys = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.008, 0.18), keysMat);
  keys.position.set(0, 0.015, 0.02);
  g.add(keys);

  const lid = new THREE.Group();
  lid.position.set(0, 0.012, -0.13);
  lid.rotation.x = -1.25;
  const lidBack = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.27, 0.02), baseMat);
  lidBack.position.set(0, 0.135, 0);
  lid.add(lidBack);

  const screen = new THREE.Mesh(new THREE.PlaneGeometry(0.38, 0.23), screenMat);
  screen.position.set(0, 0.135, 0.012);
  lid.add(screen);
  g.add(lid);

  g.position.set(0, -0.04, 0.04);
  g.rotation.x = 0.22;
  g.scale.setScalar(1.35);
  return g;
}

function buildComb(): THREE.Group {
  const g = new THREE.Group();
  const mat = new THREE.MeshToonMaterial({ color: 0x2dd4bf });
  const handle = new THREE.Mesh(new THREE.BoxGeometry(0.035, 0.16, 0.016), mat);
  g.add(handle);
  const spine = new THREE.Mesh(new THREE.BoxGeometry(0.04, 0.17, 0.018), mat);
  spine.position.set(0.02, 0.12, 0);
  g.add(spine);
  for (let i = 0; i < 6; i++) {
    const tooth = new THREE.Mesh(new THREE.BoxGeometry(0.065, 0.012, 0.012), mat);
    tooth.position.set(-0.025, 0.055 + i * 0.026, 0);
    g.add(tooth);
  }
  g.rotation.z = 0.2;
  g.scale.setScalar(1.85);
  return g;
}

function buildWaterBottle(): THREE.Group {
  const g = new THREE.Group();
  const bottleMat = new THREE.MeshToonMaterial({ color: 0x38bdf8, transparent: true, opacity: 0.85 });
  const capMat = new THREE.MeshToonMaterial({ color: 0xe2e8f0 });
  const body = new THREE.Mesh(new THREE.CylinderGeometry(0.052, 0.055, 0.2, 12), bottleMat);
  body.position.set(0, 0.04, 0);
  g.add(body);
  const neck = new THREE.Mesh(new THREE.CylinderGeometry(0.026, 0.048, 0.045, 12), bottleMat);
  neck.position.set(0, 0.16, 0);
  g.add(neck);
  const cap = new THREE.Mesh(new THREE.CylinderGeometry(0.028, 0.028, 0.03, 12), capMat);
  cap.position.set(0, 0.195, 0);
  g.add(cap);
  g.scale.setScalar(1.9);
  return g;
}

function buildCoffee(): THREE.Group {
  const g = new THREE.Group();
  const cupMat = new THREE.MeshToonMaterial({ color: 0xfef3c7 });
  const coffeeMat = new THREE.MeshBasicMaterial({ color: 0x451a03 });
  const cup = new THREE.Mesh(new THREE.CylinderGeometry(0.058, 0.048, 0.13, 12), cupMat);
  cup.position.set(0, 0.02, 0);
  g.add(cup);
  const liquid = new THREE.Mesh(new THREE.CylinderGeometry(0.052, 0.052, 0.01, 12), coffeeMat);
  liquid.position.set(0, 0.082, 0);
  g.add(liquid);
  const handle = new THREE.Mesh(new THREE.TorusGeometry(0.036, 0.01, 6, 12, Math.PI), cupMat);
  handle.rotation.z = -Math.PI / 2;
  handle.position.set(0.055, 0.02, 0);
  g.add(handle);
  g.scale.setScalar(1.9);
  return g;
}

function buildBook(): THREE.Group {
  const g = new THREE.Group();
  const coverMat = new THREE.MeshToonMaterial({ color: 0x8b5cf6 });
  const pageMat = new THREE.MeshToonMaterial({ color: 0xf8fafc });
  const leftCover = new THREE.Mesh(new THREE.BoxGeometry(0.16, 0.015, 0.22), coverMat);
  leftCover.position.set(-0.08, 0, 0);
  leftCover.rotation.z = 0.22;
  g.add(leftCover);
  const rightCover = new THREE.Mesh(new THREE.BoxGeometry(0.16, 0.015, 0.22), coverMat);
  rightCover.position.set(0.08, 0, 0);
  rightCover.rotation.z = -0.22;
  g.add(rightCover);
  const leftPage = new THREE.Mesh(new THREE.BoxGeometry(0.14, 0.02, 0.2), pageMat);
  leftPage.position.set(-0.075, 0.014, 0);
  leftPage.rotation.z = 0.22;
  g.add(leftPage);
  const rightPage = new THREE.Mesh(new THREE.BoxGeometry(0.14, 0.02, 0.2), pageMat);
  rightPage.position.set(0.075, 0.014, 0);
  rightPage.rotation.z = -0.22;
  g.add(rightPage);
  g.rotation.x = 0.35;
  g.scale.setScalar(1.55);
  return g;
}

function buildMagnifyingGlass(): THREE.Group {
  const g = new THREE.Group();
  const rimMat = new THREE.MeshToonMaterial({ color: 0xd97706 });
  const handleMat = new THREE.MeshToonMaterial({ color: 0x78350f });
  const lensMat = new THREE.MeshBasicMaterial({ color: 0x7dd3fc, transparent: true, opacity: 0.45 });
  const handle = new THREE.Mesh(new THREE.CylinderGeometry(0.016, 0.02, 0.16, 8), handleMat);
  handle.position.set(0, -0.02, 0);
  g.add(handle);
  const rim = new THREE.Mesh(new THREE.TorusGeometry(0.075, 0.014, 8, 18), rimMat);
  rim.position.set(0, 0.12, 0);
  g.add(rim);
  const lens = new THREE.Mesh(new THREE.CircleGeometry(0.07, 16), lensMat);
  lens.position.set(0, 0.12, 0);
  g.add(lens);
  g.scale.setScalar(1.85);
  return g;
}

function buildGamepad(): THREE.Group {
  const g = new THREE.Group();
  const bodyMat = new THREE.MeshToonMaterial({ color: 0x334155 });
  const btnMat = new THREE.MeshBasicMaterial({ color: 0x4ade80 });
  const body = new THREE.Mesh(new THREE.BoxGeometry(0.24, 0.07, 0.12), bodyMat);
  g.add(body);
  for (const s of [-1, 1]) {
    const grip = new THREE.Mesh(new THREE.CylinderGeometry(0.035, 0.028, 0.11, 8), bodyMat);
    grip.position.set(s * 0.1, -0.035, 0.02);
    grip.rotation.z = s * 0.35;
    g.add(grip);
  }
  const btn = new THREE.Mesh(new THREE.SphereGeometry(0.016, 8, 8), btnMat);
  btn.position.set(0.07, 0.04, 0.01);
  g.add(btn);
  g.rotation.x = 0.35;
  g.scale.setScalar(1.55);
  return g;
}

function buildHeadphones(): THREE.Group {
  const g = new THREE.Group();
  const bandMat = new THREE.MeshToonMaterial({ color: 0x1e293b });
  const accentMat = new THREE.MeshBasicMaterial({ color: 0x22d3ee });
  const band = new THREE.Mesh(new THREE.TorusGeometry(0.26, 0.028, 8, 20, Math.PI), bandMat);
  band.position.set(0, 0.02, 0);
  g.add(band);
  for (const s of [-1, 1]) {
    const cup = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.08, 0.05, 12), bandMat);
    cup.rotation.z = Math.PI / 2;
    cup.position.set(s * 0.27, -0.04, 0);
    g.add(cup);
    const ring = new THREE.Mesh(new THREE.TorusGeometry(0.05, 0.01, 6, 14), accentMat);
    ring.rotation.y = Math.PI / 2;
    ring.position.set(s * 0.298, -0.04, 0);
    g.add(ring);
  }
  g.scale.setScalar(1.3);
  return g;
}

type Vec3 = [number, number, number];

/** How a prop is carried. Offsets are in arm lengths from the shoulders; x is toward the character's right. */
interface CarrySpec {
  hands: "both" | "right";
  anchor: Vec3;
  rot: Vec3;
  /** Where each wrist goes, in metres from the prop's origin. */
  grips: { left?: Vec3; right?: Vec3 };
  curl: number;
  /** Right hand orientation as an offset from its rest pose; the left hand mirrors it. */
  handEuler: Vec3;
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
      anchor: [0, -0.55, 0.6],
      rot: [0, 0, 0],
      grips: { left: [-0.12, 0.05, 0.15], right: [0.12, 0.05, 0.15] },
      curl: 0.3,
      handEuler: [0, 0, 0],
    },
  },
  book: {
    build: buildBook,
    socket: "carry",
    carry: {
      hands: "both",
      anchor: [0, -0.4, 0.55],
      rot: [-0.2, 0, 0],
      grips: { left: [-0.25, -0.02, 0.08], right: [0.25, -0.02, 0.08] },
      curl: 0.45,
      handEuler: [0, 0, 0],
    },
  },
  gamepad: {
    build: buildGamepad,
    socket: "carry",
    carry: {
      hands: "both",
      anchor: [0, -0.5, 0.56],
      rot: [-0.1, 0, 0],
      grips: { left: [-0.17, -0.08, 0.13], right: [0.17, -0.08, 0.13] },
      curl: 0.65,
      handEuler: [0, 0, 0],
    },
  },
  coffee: {
    build: buildCoffee,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.3, -0.5, 0.5],
      rot: [0, 0, 0],
      grips: { right: [0.02, -0.06, -0.09] },
      curl: 0.85,
      handEuler: [0, 0, 0],
    },
  },
  water_bottle: {
    build: buildWaterBottle,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.3, -0.5, 0.5],
      rot: [0, 0, 0],
      grips: { right: [0, -0.06, -0.09] },
      curl: 0.85,
      handEuler: [0, 0, 0],
    },
  },
  comb: {
    build: buildComb,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.3, -0.5, 0.5],
      rot: [0, 0, 0],
      grips: { right: [0, -0.07, -0.08] },
      curl: 0.8,
      handEuler: [0, 0, 0],
    },
  },
  magnifying_glass: {
    build: buildMagnifyingGlass,
    socket: "carry",
    carry: {
      hands: "right",
      anchor: [0.3, -0.5, 0.5],
      rot: [0, 0, 0],
      grips: { right: [0, -0.1, -0.08] },
      curl: 0.8,
      handEuler: [0, 0, 0],
    },
  },
  headphones: { build: buildHeadphones, socket: "head" },
};

/** How the current action moves a carried prop, in arm lengths and radians (x toward the character's right). */
export interface CarryMod {
  pos: Vec3;
  rot: Vec3;
  /** Extra wrist height per hand, in metres, for typing. */
  tapLeft: number;
  tapRight: number;
}

export interface HeldGrips {
  left?: THREE.Vector3;
  right?: THREE.Vector3;
  weight: number;
  curl: number;
  handEuler: Vec3;
}

const EQUIP_SECS = 0.8;
const tmpA = new THREE.Vector3();
const tmpB = new THREE.Vector3();
const tmpQ = new THREE.Quaternion();

export const NO_MOD: CarryMod = { pos: [0, 0, 0], rot: [0, 0, 0], tapLeft: 0, tapRight: 0 };

export class PropManager {
  private current: MascotProp = "none";
  private activeMesh: THREE.Group | null = null;
  private activeParent: THREE.Object3D | null = null;
  private spec: PropSpec | null = null;
  private popProgress = 1;
  private equip = 1;
  private particles: SparkleParticle[] = [];
  private particleGroup = new THREE.Group();
  private sparkleGeo = new THREE.OctahedronGeometry(0.032, 0);
  private sparkleMat = new THREE.MeshBasicMaterial({ color: 0xa7f3d0, transparent: true, opacity: 0.95 });

  private carry = new THREE.Object3D();
  private armLen = 0.55;
  private rightX = 1;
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

  /** Builds a frame that follows the chest, placed relative to the shoulders so it fits any model. */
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
    const arm = (u: THREE.Object3D, l: THREE.Object3D, h: THREE.Object3D) => pos(u).distanceTo(pos(l)) + pos(l).distanceTo(pos(h));
    this.armLen = (arm(b.leftUpperArm, b.leftLowerArm, b.leftHand) + arm(b.rightUpperArm, b.rightLowerArm, b.rightHand)) / 2;
    this.rightX = rs.x >= ls.x ? 1 : -1;

    const mid = ls.clone().add(rs).multiplyScalar(0.5);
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

  /** The arm length the carry frame was built from, for tuning. */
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
    this.placeContainer(0);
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

  /** Positions the prop in the carry frame: action mod, equip rise and the lag from body motion. */
  private placeContainer(dt: number): void {
    const c = this.spec?.carry;
    if (!this.activeMesh || !c || this.activeParent !== this.carry) return;
    const L = this.armLen;
    const rx = this.rightX;
    const rise = 1 - easeOutBack(this.equip);
    const p = this.mod.pos;
    this.activeMesh.position.set(
      (c.anchor[0] + p[0]) * L * rx + this.lag.x,
      (c.anchor[1] + p[1] - rise * 0.55) * L + this.lag.y,
      (c.anchor[2] + p[2] - rise * 0.2) * L + this.lag.z,
    );
    const r = this.mod.rot;
    this.activeMesh.rotation.set(
      c.rot[0] + r[0] + this.lag.z * 2.2,
      c.rot[1] + r[1] * rx,
      c.rot[2] + r[2] * rx - this.lag.x * 2.2,
    );
    void dt;
  }

  update(dt: number): void {
    if (this.activeMesh && this.popProgress < 1) {
      this.popProgress = Math.min(1, this.popProgress + dt * 3.8);
      const t = this.popProgress;
      const scale = t < 0.7 ? (t / 0.7) * 1.18 : 1.18 - ((t - 0.7) / 0.3) * 0.18;
      this.activeMesh.scale.setScalar(Math.max(0.01, scale));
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

  /** Runs after the body pose is set: lags the prop behind the chest and works out where the wrists should go. */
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
      tmpB.clampLength(0, 4).multiplyScalar(-0.03);
      this.carry.getWorldQuaternion(tmpQ).invert();
      tmpB.applyQuaternion(tmpQ).clampLength(0, 0.07);
      this.lag.lerp(tmpB, 1 - Math.exp(-dt * 12));
    }
    this.lastAnchor.copy(tmpA);
    this.hasLast = true;

    this.placeContainer(dt);
    this.activeMesh.updateMatrixWorld(true);

    const rx = this.rightX;
    const wrist = (g: Vec3, tap: number) => this.activeMesh!.localToWorld(new THREE.Vector3(g[0] * rx, g[1] + tap, g[2]));
    const weight = smooth01(this.equip * 1.6 - 0.15);
    this.grips = {
      left: c.grips.left ? wrist(c.grips.left, this.mod.tapLeft) : undefined,
      right: c.grips.right ? wrist(c.grips.right, this.mod.tapRight) : undefined,
      weight,
      curl: c.curl,
      handEuler: c.handEuler,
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
  const c1 = 1.4;
  const c3 = c1 + 1;
  const x = Math.min(1, Math.max(0, t)) - 1;
  return 1 + c3 * x * x * x + c1 * x * x;
}

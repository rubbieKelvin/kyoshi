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

function buildPropMesh(prop: MascotProp): { group: THREE.Group; socket: "right" | "left" | "chest" | "head" } | null {
  switch (prop) {
    case "none":
      return null;
    case "laptop":
      return { group: buildLaptop(), socket: "chest" };
    case "comb":
      return { group: buildComb(), socket: "right" };
    case "water_bottle":
      return { group: buildWaterBottle(), socket: "right" };
    case "coffee":
      return { group: buildCoffee(), socket: "right" };
    case "book":
      return { group: buildBook(), socket: "chest" };
    case "magnifying_glass":
      return { group: buildMagnifyingGlass(), socket: "right" };
    case "gamepad":
      return { group: buildGamepad(), socket: "chest" };
    case "headphones":
      return { group: buildHeadphones(), socket: "head" };
  }
}

export class PropManager {
  private current: MascotProp = "none";
  private activeMesh: THREE.Group | null = null;
  private activeParent: THREE.Object3D | null = null;
  private popProgress = 1;
  private particles: SparkleParticle[] = [];
  private particleGroup = new THREE.Group();
  private sparkleGeo = new THREE.OctahedronGeometry(0.032, 0);
  private sparkleMat = new THREE.MeshBasicMaterial({ color: 0xa7f3d0, transparent: true, opacity: 0.95 });

  constructor(private rig: MascotRig) {
    this.rig.root.add(this.particleGroup);
  }

  get prop(): MascotProp {
    return this.current;
  }

  setProp(next: MascotProp): void {
    if (next === this.current) return;
    this.clearCurrent();
    this.current = next;
    const built = buildPropMesh(next);
    if (!built) {
      this.spawnSparkles(this.rig.chestSocket, 8);
      return;
    }
    const parent =
      built.socket === "right"
        ? this.rig.rightHandSocket
        : built.socket === "left"
          ? this.rig.leftHandSocket
          : built.socket === "head"
            ? this.rig.headSocket
            : this.rig.chestSocket;
    const container = new THREE.Group();
    container.add(built.group);
    container.scale.setScalar(0.01);
    parent.add(container);
    this.activeMesh = container;
    this.activeParent = parent;
    this.popProgress = 0;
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

  update(dt: number): void {
    if (this.activeMesh && this.popProgress < 1) {
      this.popProgress = Math.min(1, this.popProgress + dt * 3.8);
      // Elastic overshoot curve: 0 -> 1.18 -> 1.0
      const t = this.popProgress;
      const scale = t < 0.7 ? (t / 0.7) * 1.18 : 1.18 - ((t - 0.7) / 0.3) * 0.18;
      this.activeMesh.scale.setScalar(Math.max(0.01, scale));
    }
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

  dispose(): void {
    this.clearCurrent();
    for (const p of this.particles) {
      this.particleGroup.remove(p.mesh);
      (p.mesh.material as THREE.Material).dispose();
    }
    this.particles = [];
    this.sparkleGeo.dispose();
    this.sparkleMat.dispose();
  }
}

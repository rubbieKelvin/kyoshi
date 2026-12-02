// Generates public/mascot/sheet.png and sheet.json: a chibi character with braids, headphones and a hoodie.
// Shapes are SVG; rasterised with rsvg-convert (brew/port install librsvg). Run: node scripts/mascot-sheet.mjs [--preview]
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const OUT_DIR = resolve(import.meta.dirname, "../public/mascot");
const FW = 128;
const FH = 128;
const GROUND = 124;
const SCALE = 1.15;

const C = {
  line: "#17130f",
  skin: "#5a3621",
  skinShade: "#472a19",
  hair: "#141414",
  hairHi: "#3a3a3a",
  phones: "#2f3d38",
  phonesHi: "#43554e",
  hoodie: "#24272d",
  hoodieShade: "#181a1f",
  pants: "#30343c",
  shoe: "#f4f4f4",
  accent: "#3ff0e0",
  white: "#ffffff",
  mouth: "#2a120a",
  tongue: "#c9575b",
};

const SPEC = {
  frameWidth: FW,
  frameHeight: FH,
  anims: {
    idle: { row: 0, frames: 12, fps: 6, loop: true },
    jump: { row: 1, frames: 10, fps: 12, loop: false },
    wave: { row: 2, frames: 12, fps: 10, loop: false },
    dance: { row: 3, frames: 16, fps: 10, loop: false },
    spin: { row: 4, frames: 10, fps: 12, loop: false },
    sleep: { row: 5, frames: 6, fps: 3, loop: true },
  },
};

const TAU = Math.PI * 2;
const n = (v) => +v.toFixed(2);

function stroked(d, fill, width = 2.4, extra = "") {
  return `<path d="${d}" fill="${fill}" stroke="${C.line}" stroke-width="${width}" stroke-linejoin="round" stroke-linecap="round" ${extra}/>`;
}

/** A tube with an outline: the outline is a wider stroke under the fill stroke. */
function tube(d, color, w) {
  return (
    `<path d="${d}" fill="none" stroke="${C.line}" stroke-width="${w + 3}" stroke-linecap="round"/>` +
    `<path d="${d}" fill="none" stroke="${color}" stroke-width="${w}" stroke-linecap="round"/>`
  );
}

function braid(x0, y0, cx, cy, x1, y1) {
  const d = `M ${n(x0)} ${n(y0)} Q ${n(cx)} ${n(cy)} ${n(x1)} ${n(y1)}`;
  return (
    tube(d, C.hair, 4.6) +
    `<path d="${d}" fill="none" stroke="${C.hairHi}" stroke-width="3" stroke-dasharray="1.3 2.4"/>` +
    `<rect x="${n(x1 - 2.6)}" y="${n(y1 - 1)}" width="5.2" height="4" rx="1.2" fill="${C.accent}" stroke="${C.line}" stroke-width="1.4"/>`
  );
}

/** Braids hanging from under the head, outward by `swing` px. */
function braids(swing, back) {
  const out = [];
  const sets = back
    ? [
        [-18, -30],
        [-11, -27],
        [-4, -25],
        [4, -25],
        [11, -27],
        [18, -30],
      ]
    : [
        [-22, -33],
        [-27, -31],
        [22, -33],
        [27, -31],
      ];
  for (const [x, yEnd] of sets) {
    const s = Math.sign(x);
    const sx = x * 0.7;
    out.push(braid(sx, -62, x + s * 2 + swing * 0.4, -46, x + s * 3 + swing, yEnd));
  }
  // Outer side braids, partly behind the ear cups.
  if (!back) {
    out.push(braid(-20, -66, -30 + swing * 0.4, -52, -32 + swing, -36));
    out.push(braid(20, -66, 30 + swing * 0.4, -52, 32 + swing, -36));
  }
  return out.join("");
}

function arm(side, angleDeg) {
  const x = side * 15;
  const y = -38;
  return (
    `<g transform="translate(${x} ${y}) rotate(${n(angleDeg)})">` +
    tube("M 0 0 L 0 13", C.hoodie, 8) +
    `<path d="M -4 11 L 4 11" stroke="${C.accent}" stroke-width="1.6" stroke-linecap="round"/>` +
    `<circle cx="0" cy="17" r="4.4" fill="${C.skin}" stroke="${C.line}" stroke-width="2.2"/>` +
    `</g>`
  );
}

function body(back) {
  const torso =
    "M -14 -43 Q 0 -47 14 -43 Q 19 -41 19 -33 L 20 -17 Q 20 -12 15 -12 L -15 -12 Q -20 -12 -20 -17 L -19 -33 Q -19 -41 -14 -43 Z";
  let s = stroked(torso, C.hoodie);
  if (back) {
    s += stroked("M -12 -43 Q 0 -30 12 -43", C.hoodieShade, 2);
  } else {
    s += `<path d="M -11 -13 L -9 -23 L 9 -23 L 11 -13" fill="${C.hoodieShade}" stroke="${C.line}" stroke-width="1.6" stroke-linejoin="round"/>`;
    s += `<path d="M -4 -42 L -5 -31 M 4 -42 L 5 -31" stroke="${C.accent}" stroke-width="1.6" stroke-linecap="round"/>`;
    s += `<circle cx="-5" cy="-30" r="1.4" fill="${C.accent}"/><circle cx="5" cy="-30" r="1.4" fill="${C.accent}"/>`;
  }
  s += `<path d="M -19 -16 L 19 -16" stroke="${C.accent}" stroke-width="1.4" opacity="0.8"/>`;
  return s;
}

function legs(spread) {
  let s = "";
  for (const side of [-1, 1]) {
    const x = side * (7 + spread);
    s += tube(`M ${x} -14 L ${x} -6`, C.pants, 7);
    s += `<path d="M ${x - 8} -1 Q ${x - 8} -8 ${x} -8 Q ${x + 8} -8 ${x + 8} -1 Z" fill="${C.shoe}" stroke="${C.line}" stroke-width="2.2" stroke-linejoin="round"/>`;
    s += `<path d="M ${x - 7} -2.2 L ${x + 7} -2.2" stroke="${C.accent}" stroke-width="1.6"/>`;
  }
  return s;
}

function eyes(state, look) {
  let s = "";
  for (const side of [-1, 1]) {
    const x = side * 9;
    const y = -58;
    if (state === "closed") {
      s += `<path d="M ${x - 5} ${y} Q ${x} ${y + 4} ${x + 5} ${y}" fill="none" stroke="${C.line}" stroke-width="2.2" stroke-linecap="round"/>`;
    } else if (state === "happy") {
      s += `<path d="M ${x - 5} ${y + 2} Q ${x} ${y - 5} ${x + 5} ${y + 2}" fill="none" stroke="${C.line}" stroke-width="2.4" stroke-linecap="round"/>`;
    } else {
      const big = state === "wide";
      const ry = big ? 8.2 : 7.4;
      s += `<ellipse cx="${x}" cy="${y}" rx="${big ? 7 : 6.4}" ry="${ry}" fill="${C.white}" stroke="${C.line}" stroke-width="2"/>`;
      s += `<circle cx="${n(x + look)}" cy="${y + 0.8}" r="${big ? 1.9 : 2.3}" fill="${C.line}"/>`;
    }
  }
  return s;
}

function brows(state) {
  const lift = state === "wide" || state === "happy" ? -2 : state === "closed" ? 1 : 0;
  let s = "";
  for (const side of [-1, 1]) {
    const x = side * 9;
    const y = -68 + lift;
    s += `<path d="M ${x - side * 5} ${y + 1} Q ${x} ${y - 1.5} ${x + side * 5} ${y + 0.5}" fill="none" stroke="${C.hair}" stroke-width="2.6" stroke-linecap="round"/>`;
  }
  return s;
}

function mouth(state) {
  switch (state) {
    case "open":
      return (
        `<path d="M -5 -48 Q 0 -47 5 -48 Q 4 -41 0 -41 Q -4 -41 -5 -48 Z" fill="${C.mouth}" stroke="${C.line}" stroke-width="1.6" stroke-linejoin="round"/>` +
        `<path d="M -2.6 -42.2 Q 0 -44.5 2.6 -42.2" fill="${C.tongue}"/>`
      );
    case "o":
      return `<ellipse cx="0" cy="-45.5" rx="2.2" ry="2.6" fill="${C.mouth}" stroke="${C.line}" stroke-width="1.4"/>`;
    case "flat":
      return `<path d="M -3 -46 L 3 -46" stroke="${C.line}" stroke-width="1.8" stroke-linecap="round"/>`;
    default:
      return `<path d="M -5 -47.5 Q 0 -43.5 5 -47.5" fill="none" stroke="${C.line}" stroke-width="2" stroke-linecap="round"/>`;
  }
}

function headphones(back) {
  let s = tube("M -27 -62 C -29 -94 29 -94 27 -62", C.phones, 4.2);
  s += `<path d="M -20 -84 C -10 -91 10 -91 20 -84" fill="none" stroke="${C.phonesHi}" stroke-width="1.4" stroke-linecap="round"/>`;
  for (const side of [-1, 1]) {
    const x = side * 27;
    s += `<rect x="${x - 5.5}" y="-71" width="11" height="18" rx="4.5" fill="${C.phones}" stroke="${C.line}" stroke-width="2.2"/>`;
    s += `<rect x="${x + side * 2.2 - 1.4}" y="-66" width="2.8" height="8" rx="1.4" fill="${C.accent}"/>`;
    if (back) s += `<rect x="${x - 3}" y="-69" width="2" height="5" rx="1" fill="${C.phonesHi}"/>`;
  }
  return s;
}

function head(p) {
  const back = p.back;
  let s = stroked("M -25 -62 C -25 -80 -14 -86 0 -86 C 14 -86 25 -80 25 -62 C 25 -46 14 -38 0 -38 C -14 -38 -25 -46 -25 -62 Z", back ? C.hair : C.skin);
  if (back) {
    // Cornrows running down the back of the head into the braids.
    for (const x of [-15, -8, 0, 8, 15]) {
      s += `<path d="M ${x * 0.5} -84 Q ${x * 1.15} -64 ${x * 1.05} -44" fill="none" stroke="${C.hairHi}" stroke-width="2.4" stroke-dasharray="1.4 2.2" stroke-linecap="round"/>`;
    }
  } else {
    // Hair cap with a hairline, then cornrows sweeping back.
    s += stroked(
      "M -25.5 -60 C -27 -82 -14 -88 0 -88 C 14 -88 27 -82 25.5 -60 C 23 -67 18 -71 11 -72.5 C 4 -74 -4 -74 -11 -72.5 C -18 -71 -23 -67 -25.5 -60 Z",
      C.hair,
    );
    for (const x of [-15, -7.5, 0, 7.5, 15]) {
      s += `<path d="M ${x} ${-73 + Math.abs(x) * 0.25} Q ${x * 0.9} -82 ${x * 0.55} -87" fill="none" stroke="${C.hairHi}" stroke-width="2.2" stroke-dasharray="1.4 2" stroke-linecap="round"/>`;
    }
    s += eyes(p.eyes, p.look ?? 0);
    s += brows(p.eyes);
    s += `<path d="M -1.5 -52 Q 0 -50.5 1.8 -52" fill="none" stroke="${C.skinShade}" stroke-width="1.6" stroke-linecap="round"/>`;
    s += mouth(p.mouth);
    for (const [x, y] of [
      [-3, -40.6],
      [0, -40],
      [3, -40.6],
    ]) {
      s += `<circle cx="${x}" cy="${y}" r="0.6" fill="${C.line}"/>`;
    }
  }
  s += headphones(back);
  return s;
}

/** One pose of the character in frame space (feet at the bottom centre). */
function character(p) {
  const {
    dx = 0,
    dy = 0,
    rot = 0,
    sx = 1,
    sy = 1,
    headDy = 0,
    headRot = 0,
    armL = 14,
    armR = -14,
    spread = 0,
    swing = 0,
    back = false,
  } = p;
  const scaleX = Math.sign(sx || 1) * Math.max(Math.abs(sx), 0.12);
  const raised = Math.max(Math.abs(armL), Math.abs(armR)) > 95;
  const arms = arm(-1, armL) + arm(1, armR);
  return (
    `<g transform="translate(${n(FW / 2 + dx)} ${n(GROUND + dy)}) rotate(${n(rot)}) scale(${n(scaleX * SCALE)} ${n(sy * SCALE)})">` +
    (back ? "" : braids(swing, false)) +
    legs(spread) +
    (back ? arms : "") +
    body(back) +
    (back || raised ? "" : arms) +
    `<g transform="translate(0 ${n(headDy)}) rotate(${n(headRot)} 0 -46)">` +
    head(p) +
    (back ? braids(swing, true) : "") +
    `</g>` +
    (raised && !back ? arms : "") +
    `</g>`
  );
}

function zzz(t) {
  let s = "";
  for (let k = 0; k < 3; k++) {
    const u = (t + k / 3) % 1;
    const size = 7 + u * 7;
    const x = 92 + u * 20 + k * 2;
    const y = 52 - u * 34;
    const a = n(Math.min(1, (1 - u) * 1.8));
    s += `<text x="${n(x)}" y="${n(y)}" font-family="Helvetica, Arial, sans-serif" font-weight="900" font-size="${n(size)}" fill="${C.white}" stroke="${C.line}" stroke-width="1.6" paint-order="stroke" opacity="${a}">z</text>`;
  }
  return s;
}

function note(x, y, a) {
  return (
    `<g transform="translate(${n(x)} ${n(y)})" opacity="${n(a)}">` +
    `<path d="M 3 -9 L 3 0 M 3 -9 L 9 -7 L 9 -2" fill="none" stroke="${C.line}" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round"/>` +
    `<path d="M 3 -9 L 3 0 M 3 -9 L 9 -7 L 9 -2" fill="none" stroke="${C.accent}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>` +
    `<ellipse cx="1" cy="0.5" rx="2.6" ry="2" fill="${C.accent}" stroke="${C.line}" stroke-width="1.3"/>` +
    `<ellipse cx="7" cy="-1.5" rx="2.6" ry="2" fill="${C.accent}" stroke="${C.line}" stroke-width="1.3"/>` +
    `</g>`
  );
}

function sparkle(x, y, r, a) {
  const d = `M ${x} ${y - r} Q ${x} ${y} ${x + r} ${y} Q ${x} ${y} ${x} ${y + r} Q ${x} ${y} ${x - r} ${y} Q ${x} ${y} ${x} ${y - r} Z`;
  return `<path d="${d}" fill="${C.accent}" stroke="${C.line}" stroke-width="1.2" stroke-linejoin="round" opacity="${n(a)}"/>`;
}

function shadow(scale) {
  return `<ellipse cx="64" cy="${GROUND - 0.5}" rx="${n(25 * scale)}" ry="${n(3.6 * scale)}" fill="#000" opacity="${n(0.22 * scale)}"/>`;
}

const FRAMES = {
  idle(i, f) {
    const t = i / f;
    const b = Math.sin(t * TAU);
    const blink = i === 9;
    return (
      shadow(1) +
      character({
        dy: 0,
        sy: 1 + b * 0.015,
        headDy: b * 1.2,
        armL: 14 + b * 3,
        armR: -14 - b * 3,
        swing: b * 0.8,
        eyes: blink ? "closed" : "open",
        look: i < 5 ? 0 : i < 8 ? 1.6 : -1.2,
        mouth: "smile",
      })
    );
  },
  jump(i) {
    // crouch, launch, rise, apex, fall, land, settle
    const P = [
      { sy: 0.9, sx: 1.08, dy: 0, armL: 30, armR: -30, eyes: "open", mouth: "smile" },
      { sy: 0.84, sx: 1.12, dy: 0, armL: 40, armR: -40, eyes: "happy", mouth: "smile" },
      { sy: 1.1, sx: 0.92, dy: -7, armL: 110, armR: -110, eyes: "wide", mouth: "open", swing: 3 },
      { sy: 1.05, sx: 0.96, dy: -14, armL: 118, armR: -118, eyes: "wide", mouth: "open", swing: 4 },
      { sy: 1, sx: 1, dy: -18, armL: 122, armR: -122, eyes: "happy", mouth: "open", swing: 1, spark: true },
      { sy: 1, sx: 1, dy: -17, armL: 118, armR: -118, eyes: "happy", mouth: "open", swing: -2, spark: true },
      { sy: 1.04, sx: 0.97, dy: -10, armL: 100, armR: -100, eyes: "wide", mouth: "o", swing: -5 },
      { sy: 1.06, sx: 0.95, dy: -3, armL: 70, armR: -70, eyes: "wide", mouth: "o", swing: -6 },
      { sy: 0.86, sx: 1.12, dy: 0, armL: 40, armR: -40, eyes: "happy", mouth: "smile", swing: -3 },
      { sy: 0.97, sx: 1.02, dy: 0, armL: 18, armR: -18, eyes: "open", mouth: "smile" },
    ][i];
    let s = shadow(1 - Math.min(-P.dy, 18) / 30);
    s += character({ ...P, spread: P.sy < 0.92 ? 2 : 0 });
    if (P.spark) s += sparkle(34, 30, 5, 1) + sparkle(96, 22, 4, 1) + sparkle(100, 46, 3, 0.8);
    return s;
  },
  wave(i, f) {
    const t = i / f;
    const env = Math.min(1, i / 2, (f - 1 - i) / 2);
    const armR = -14 + (-115 + 14) * env + Math.sin(t * TAU * 3) * 25 * env;
    return (
      shadow(1) +
      character({
        armR,
        armL: 14,
        headRot: -4 * env,
        rot: -2 * env,
        eyes: env > 0.5 ? (i % 4 === 1 ? "happy" : "open") : "open",
        look: 1.4 * env,
        mouth: env > 0.5 ? "open" : "smile",
      })
    );
  },
  dance(i, f) {
    const t = i / f;
    const beat = Math.sin(t * TAU * 2);
    const bounce = Math.abs(Math.cos(t * TAU * 2));
    const half = i % 8 < 4;
    let s = shadow(1);
    s += character({
      dx: beat * 9,
      dy: -bounce * 7 - Math.abs(beat) * 3,
      rot: beat * 9,
      sy: 1 - (1 - bounce) * 0.06,
      headRot: -beat * 8,
      armL: half ? 115 + beat * 12 : 40 - beat * 20,
      armR: half ? -40 - beat * 20 : -115 + beat * 12,
      spread: 2,
      swing: -beat * 5,
      eyes: "happy",
      mouth: i % 4 < 2 ? "open" : "smile",
    });
    const u = t;
    s += note(16 + Math.sin(u * TAU) * 4, 52 - (u * 30) % 30, 0.9);
    s += note(100 + Math.cos(u * TAU) * 4, 40 - ((u + 0.5) * 30) % 30, 0.9);
    return s;
  },
  spin(i, f) {
    const t = i / f;
    const sx = Math.cos(t * TAU);
    const hop = Math.sin(t * Math.PI);
    let s = shadow(1 - hop * 0.3);
    if (i > 0 && i < f - 1) {
      for (const [y, w] of [
        [66, 20],
        [92, 16],
      ]) {
        s += `<path d="M ${64 - 34} ${y - hop * 10} Q 64 ${y + 8 - hop * 10} ${64 + 34} ${y - hop * 10}" fill="none" stroke="${C.accent}" stroke-width="2" stroke-linecap="round" stroke-dasharray="${w} 60" stroke-dashoffset="${-i * 12}" opacity="0.85"/>`;
      }
    }
    s += character({
      sx,
      dy: -hop * 10,
      back: sx < 0,
      armL: 40 + hop * 40,
      armR: -40 - hop * 40,
      swing: Math.sin(t * TAU) * 6,
      eyes: i === 0 || i === f - 1 ? "open" : "happy",
      mouth: "open",
    });
    return s;
  },
  sleep(i, f) {
    const t = i / f;
    const b = Math.sin(t * TAU);
    return (
      shadow(1) +
      character({
        dy: 2,
        sy: 0.96 + b * 0.02,
        headDy: 3 + b * 1.2,
        headRot: 9,
        armL: 6,
        armR: -6,
        swing: 2,
        eyes: "closed",
        mouth: i % 3 === 0 ? "o" : "flat",
      }) +
      zzz(t)
    );
  },
};

function buildSvg() {
  const anims = Object.entries(SPEC.anims);
  const cols = Math.max(...anims.map(([, a]) => a.frames));
  const rows = Math.max(...anims.map(([, a]) => a.row)) + 1;
  let body = "";
  for (const [name, a] of anims) {
    for (let i = 0; i < a.frames; i++) {
      body += `<g transform="translate(${i * FW} ${a.row * FH})"><svg width="${FW}" height="${FH}" overflow="hidden">${FRAMES[name](i, a.frames)}</svg></g>`;
    }
  }
  return {
    svg: `<svg xmlns="http://www.w3.org/2000/svg" width="${cols * FW}" height="${rows * FH}" viewBox="0 0 ${cols * FW} ${rows * FH}">${body}</svg>`,
  };
}

const { svg } = buildSvg();
const svgPath = join(tmpdir(), "kyoshi-mascot-sheet.svg");
writeFileSync(svgPath, svg);
mkdirSync(OUT_DIR, { recursive: true });
execFileSync("rsvg-convert", ["-o", join(OUT_DIR, "sheet.png"), svgPath]);
writeFileSync(join(OUT_DIR, "sheet.json"), JSON.stringify(SPEC, null, 2) + "\n");

if (process.argv.includes("--preview")) {
  const preview = join(dirname(svgPath), "kyoshi-mascot-preview.png");
  execFileSync("rsvg-convert", ["-z", "3", "-b", "#cfd8e3", "-o", preview, svgPath]);
  console.log(preview);
}
console.log(`wrote ${join(OUT_DIR, "sheet.png")} and sheet.json`);

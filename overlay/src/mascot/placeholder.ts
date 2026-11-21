import { ANIMS, type Anim, type SheetSpec } from "./sheet";

const BODY = "#ffb347";
const OUTLINE = "#8a4b08";

/** Draws one frame of a simple blob character; `t` runs from 0 to just under 1 over the animation. */
export function drawFrame(ctx: CanvasRenderingContext2D, anim: Anim, t: number, w: number, h: number): void {
  const cx = w / 2;
  const baseY = h * 0.64;
  const tau = Math.PI * 2;
  let dx = 0;
  let dy = 0;
  let rot = 0;
  let sx = 1;
  let sy = 1;

  switch (anim) {
    case "idle":
      dy = Math.sin(t * tau) * 2;
      sy = 1 + Math.sin(t * tau) * 0.02;
      break;
    case "jump":
      dy = -Math.sin(t * Math.PI) * 42;
      sy = t < 0.15 || t > 0.85 ? 0.88 : 1.06;
      sx = 2 - sy;
      break;
    case "wave":
      dy = Math.sin(t * tau * 2) * 1.5;
      break;
    case "dance":
      dx = Math.sin(t * tau * 2) * 14;
      rot = Math.sin(t * tau * 2) * 0.28;
      dy = -Math.abs(Math.sin(t * tau * 2)) * 10;
      break;
    case "spin":
      sx = Math.cos(t * tau) || 0.001;
      break;
    case "sleep":
      dy = 6 + Math.sin(t * tau) * 2;
      sy = 0.94 + Math.sin(t * tau) * 0.02;
      break;
  }

  const back = anim === "spin" && sx < 0;
  ctx.save();
  ctx.translate(cx + dx, baseY + dy);
  ctx.rotate(rot);
  ctx.scale(Math.max(Math.abs(sx), 0.08), sy);
  ctx.lineWidth = 4;
  ctx.strokeStyle = OUTLINE;
  ctx.fillStyle = anim === "dance" ? `hsl(${30 + Math.sin(t * tau * 2) * 25} 100% 64%)` : BODY;

  // ears
  for (const side of [-1, 1]) {
    ctx.beginPath();
    ctx.moveTo(side * 16, -30);
    ctx.lineTo(side * 28, -52);
    ctx.lineTo(side * 34, -24);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  }
  // body
  ctx.beginPath();
  ctx.ellipse(0, 0, 38, 34, 0, 0, tau);
  ctx.fill();
  ctx.stroke();

  if (anim === "wave") {
    ctx.save();
    ctx.translate(36, -4);
    ctx.rotate(-0.9 + Math.sin(t * tau * 3) * 0.55);
    ctx.beginPath();
    ctx.ellipse(10, 0, 14, 8, 0, 0, tau);
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  if (!back) {
    ctx.fillStyle = OUTLINE;
    ctx.strokeStyle = OUTLINE;
    if (anim === "sleep") {
      for (const side of [-1, 1]) {
        ctx.beginPath();
        ctx.moveTo(side * 16 - 7, -4);
        ctx.lineTo(side * 16 + 7, -4);
        ctx.stroke();
      }
    } else {
      for (const side of [-1, 1]) {
        ctx.beginPath();
        ctx.arc(side * 15, -6, 5, 0, tau);
        ctx.fill();
      }
    }
    ctx.beginPath();
    ctx.arc(0, 8, anim === "jump" || anim === "dance" ? 7 : 4, 0, Math.PI);
    ctx.stroke();
    ctx.fillStyle = "rgb(255 120 120 / 0.55)";
    for (const side of [-1, 1]) {
      ctx.beginPath();
      ctx.ellipse(side * 27, 6, 6, 4, 0, 0, tau);
      ctx.fill();
    }
  }
  ctx.restore();

  if (anim === "sleep") {
    ctx.save();
    ctx.fillStyle = "#fff";
    ctx.strokeStyle = "rgb(0 0 0 / 0.5)";
    ctx.lineWidth = 3;
    ctx.font = "bold 22px system-ui";
    const k = t * 18;
    ctx.globalAlpha = 1 - t * 0.6;
    ctx.strokeText("z", cx + 30 + k, baseY - 40 - k);
    ctx.fillText("z", cx + 30 + k, baseY - 40 - k);
    ctx.restore();
  }
}

/** Builds a sheet in the same layout a real sprite sheet would have. */
export function placeholderSheet(spec: SheetSpec): HTMLCanvasElement {
  const cols = Math.max(...ANIMS.map((a) => spec.anims[a].frames));
  const rows = Math.max(...ANIMS.map((a) => spec.anims[a].row)) + 1;
  const sheet = document.createElement("canvas");
  sheet.width = cols * spec.frameWidth;
  sheet.height = rows * spec.frameHeight;
  const ctx = sheet.getContext("2d")!;
  for (const anim of ANIMS) {
    const a = spec.anims[anim];
    for (let i = 0; i < a.frames; i++) {
      ctx.save();
      ctx.translate(i * spec.frameWidth, a.row * spec.frameHeight);
      ctx.beginPath();
      ctx.rect(0, 0, spec.frameWidth, spec.frameHeight);
      ctx.clip();
      drawFrame(ctx, anim, i / a.frames, spec.frameWidth, spec.frameHeight);
      ctx.restore();
    }
  }
  return sheet;
}

export interface LoadedSheet {
  spec: SheetSpec;
  image: CanvasImageSource;
  placeholder: boolean;
}

import { placeholderSheet, type LoadedSheet } from "./placeholder";
import { DEFAULT_SPEC, isSheetSpec } from "./sheet";

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`cannot load ${url}`));
    img.src = url;
  });
}

/**
 * Real art goes in `overlay/public/mascot/` as `sheet.json` (see SheetSpec) and `sheet.png`.
 * Without it, a placeholder character is drawn so everything else can be built and tested.
 */
export async function loadSheet(base = import.meta.env.BASE_URL): Promise<LoadedSheet> {
  try {
    const res = await fetch(`${base}mascot/sheet.json`, { cache: "no-cache" });
    if (res.ok) {
      const spec: unknown = await res.json();
      if (isSheetSpec(spec)) {
        return { spec, image: await loadImage(`${base}mascot/sheet.png`), placeholder: false };
      }
      console.warn("mascot/sheet.json is not a valid sheet spec; using the placeholder");
    }
  } catch {
    // Fall through to the placeholder.
  }
  return { spec: DEFAULT_SPEC, image: placeholderSheet(DEFAULT_SPEC), placeholder: true };
}

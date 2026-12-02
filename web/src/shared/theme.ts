import type { Theme } from "./types";

// The same dark look the daemon's `dark` preset gives, so a page is readable before its first snapshot.
export const DEFAULT_THEME: Theme = {
  font_family: '-apple-system, "SF Pro Text", system-ui, sans-serif',
  font_scale_percent: 100,
  text_color: "#ffffff",
  accent: "#ff6b4a",
  panel_background: "rgb(10 12 18 / 0.82)",
  corner_radius: 12,
  text_shadow: true,
};

/** The CSS variables a theme sets; every overlay reads its look from these. */
export function themeVars(t: Theme): Record<string, string> {
  return {
    "--k-font": t.font_family,
    "--k-scale": String(t.font_scale_percent / 100),
    "--k-text": t.text_color,
    "--k-accent": t.accent,
    "--k-panel": t.panel_background,
    "--k-radius": `${t.corner_radius}px`,
    "--k-shadow": t.text_shadow ? "0 1px 3px rgb(0 0 0 / 0.8)" : "none",
  };
}

export function applyTheme(t: Theme, root: HTMLElement = document.documentElement): void {
  for (const [name, value] of Object.entries(themeVars(t))) root.style.setProperty(name, value);
}

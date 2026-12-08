import type { CSSProperties } from "vue";
import type { HudAlign, HudLayout, HudWidgetConfig, HudWidgetId, HudZone } from "../shared/types";

export const HUD_ZONES: readonly HudZone[] = [
  "top_left",
  "top_center",
  "top_right",
  "middle_left",
  "center",
  "middle_right",
  "bottom_left",
  "bottom_center",
  "bottom_right",
];

export const HUD_WIDGET_META: Record<HudWidgetId, { label: string; description: string }> = {
  chat: { label: "Chat", description: "Live chat, super chats & pinned message" },
  todo: { label: "To-Do List", description: "Active & upcoming stream tasks" },
  ticker: { label: "Notice Ticker", description: "Static banners & scrolling notices" },
  pomodoro: { label: "Pomodoro", description: "Focus & break timer dial" },
  mascot: { label: "Mascot", description: "Animated stream mascot" },
  answer: { label: "Voice Answer", description: "!whatsup & !about summary card" },
};

export const HUD_ZONE_LABELS: Record<HudZone, string> = {
  top_left: "Top Left",
  top_center: "Top Center",
  top_right: "Top Right",
  middle_left: "Middle Left",
  center: "Center",
  middle_right: "Middle Right",
  bottom_left: "Bottom Left",
  bottom_center: "Bottom Center",
  bottom_right: "Bottom Right",
};

export function widgetsInZone(layout: HudLayout, zone: HudZone): HudWidgetConfig[] {
  return layout.widgets
    .filter((w) => w.enabled && w.zone === zone)
    .slice()
    .sort((a, b) => a.order - b.order);
}

const BRB_VISIBLE: ReadonlySet<HudWidgetId> = new Set(["chat", "ticker", "mascot", "answer"]);

export function brbWidgetsInZone(layout: HudLayout, zone: HudZone): HudWidgetConfig[] {
  const out: HudWidgetConfig[] = [];
  for (const w of layout.widgets) {
    if (!BRB_VISIBLE.has(w.id)) continue;
    if (w.id === "mascot") {
      if (zone === "center") {
        out.push({
          ...w,
          enabled: true,
          zone: "center",
          align: "center",
          scale_percent: layout.brb_mascot_scale_percent ?? 100,
        });
      }
      continue;
    }
    if (w.id === "ticker") {
      if (zone === "top_center") {
        out.push({ ...w, enabled: true, zone: "top_center", align: "center" });
      }
      continue;
    }
    if (w.id === "chat" || w.id === "answer") {
      if (w.id === "answer" && !w.enabled) continue;
      const fallback: HudZone = w.id === "chat" ? "bottom_left" : "bottom_center";
      const targetZone = w.zone === "center" || w.zone === "top_center" ? fallback : w.zone;
      if (zone === targetZone) {
        out.push({ ...w, enabled: true, zone: targetZone });
      }
    }
  }
  return out.sort((a, b) => a.order - b.order);
}

export function alignToFlex(align: HudAlign): "flex-start" | "center" | "flex-end" {
  if (align === "start") return "flex-start";
  if (align === "end") return "flex-end";
  return "center";
}

export function zoneBoxStyle(zone: HudZone, layout: HudLayout): CSSProperties {
  const justifyContent = zone.startsWith("top_")
    ? "flex-start"
    : zone.startsWith("bottom_")
      ? "flex-end"
      : "center";
  const alignItems = zone.endsWith("_left")
    ? "flex-start"
    : zone.endsWith("_right")
      ? "flex-end"
      : "center";
  return {
    display: "flex",
    flexDirection: "column",
    justifyContent,
    alignItems,
    gap: `${layout.gap_px}px`,
    minWidth: 0,
    minHeight: 0,
  };
}

export function widgetBoxStyle(w: HudWidgetConfig): CSSProperties {
  const style: CSSProperties = {
    alignSelf: alignToFlex(w.align),
    maxWidth: "100%",
    minWidth: 0,
    minHeight: 0,
  };
  if (w.scale_percent !== 100) {
    style.zoom = String(w.scale_percent / 100);
  }
  if (w.font_size_px !== null) {
    (style as Record<string, string>)["--k-widget-font-size"] = `${w.font_size_px}px`;
  }
  if (w.width_px !== null) {
    style.width = `${w.width_px}px`;
  }
  if (w.max_height_px !== null) {
    if (w.id === "chat") {
      style.height = `${w.max_height_px}px`;
    }
    style.maxHeight = `${w.max_height_px}px`;
  }
  return style;
}

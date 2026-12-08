import { describe, expect, it } from "vitest";
import { defaultHudLayout } from "../shared/reducer";
import { HUD_ZONES, alignToFlex, brbWidgetsInZone, widgetBoxStyle, widgetsInZone, zoneBoxStyle } from "./layout";

describe("HUD layout helpers", () => {
  it("lists all 9 zones in 3x3 order", () => {
    expect(HUD_ZONES).toEqual([
      "top_left",
      "top_center",
      "top_right",
      "middle_left",
      "center",
      "middle_right",
      "bottom_left",
      "bottom_center",
      "bottom_right",
    ]);
  });

  it("filters disabled widgets and sorts zone widgets by order", () => {
    const layout = defaultHudLayout();
    const todo = layout.widgets.find((w) => w.id === "todo")!;
    const pomo = layout.widgets.find((w) => w.id === "pomodoro")!;
    const mascot = layout.widgets.find((w) => w.id === "mascot")!;

    todo.zone = "top_left";
    todo.order = 2;
    pomo.zone = "top_left";
    pomo.order = 1;
    mascot.zone = "top_left";
    mascot.enabled = false;

    const list = widgetsInZone(layout, "top_left");
    expect(list.map((w) => w.id)).toEqual(["pomodoro", "todo"]);
  });

  it("maps alignment and zone box flex properties", () => {
    const layout = defaultHudLayout();
    expect(alignToFlex("start")).toBe("flex-start");
    expect(alignToFlex("center")).toBe("center");
    expect(alignToFlex("end")).toBe("flex-end");

    expect(zoneBoxStyle("bottom_right", layout)).toMatchObject({
      justifyContent: "flex-end",
      alignItems: "flex-end",
      gap: "12px",
    });
  });

  it("computes widget box styles for scale, font size, and dimensions", () => {
    const layout = defaultHudLayout();
    const chat = layout.widgets.find((w) => w.id === "chat")!;
    chat.scale_percent = 320;
    chat.font_size_px = 28;
    chat.align = "end";
    const style = widgetBoxStyle(chat) as Record<string, string>;
    expect(style.alignSelf).toBe("flex-end");
    expect(style.zoom).toBe("3.2");
    expect(style["--k-widget-font-size"]).toBe("28px");
    expect(style.width).toBe("380px");
    expect(style.height).toBe("420px");
    expect(style.maxHeight).toBe("420px");
  });

  it("centers mascot and keeps chat, notice, and voice answer widgets in BRB mode", () => {
    const layout = defaultHudLayout();
    layout.brb_mascot_scale_percent = 180;
    expect(brbWidgetsInZone(layout, "top_left")).toEqual([]);
    expect(brbWidgetsInZone(layout, "top_right")).toEqual([]);
    expect(brbWidgetsInZone(layout, "bottom_right")).toEqual([]);
    const center = brbWidgetsInZone(layout, "center");
    expect(center.map((w) => w.id)).toEqual(["mascot"]);
    expect(center[0].scale_percent).toBe(180);
    expect(brbWidgetsInZone(layout, "top_center").map((w) => w.id)).toEqual(["ticker"]);
    expect(brbWidgetsInZone(layout, "bottom_left").map((w) => w.id)).toEqual(["chat"]);
    expect(brbWidgetsInZone(layout, "bottom_center").map((w) => w.id)).toEqual(["answer"]);
  });
});

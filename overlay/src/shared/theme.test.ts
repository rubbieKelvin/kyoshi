import { expect, test } from "vitest";
import { DEFAULT_THEME, themeVars } from "./theme";

test("a theme becomes the variables the overlays read", () => {
  const v = themeVars({ ...DEFAULT_THEME, font_scale_percent: 125, corner_radius: 4, accent: "#00aa88", text_shadow: false });
  expect(v["--k-scale"]).toBe("1.25");
  expect(v["--k-radius"]).toBe("4px");
  expect(v["--k-accent"]).toBe("#00aa88");
  expect(v["--k-shadow"]).toBe("none");
});

test("the shadow comes back when it is turned on", () => {
  expect(themeVars(DEFAULT_THEME)["--k-shadow"]).toContain("rgb(0 0 0");
});

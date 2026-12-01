import { describe, expect, it } from "vitest";
import { arrowUse, pick, type Box } from "./nav";

const box = (left: number, top: number, width = 100, height = 30): Box => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
});

describe("pick", () => {
  // A row of three buttons above a wide button, and one far aside below.
  const from = box(0, 0);
  const [b1, b2, wide, aside] = [box(120, 0), box(240, 0), box(0, 60, 340), box(600, 50)];
  const candidates = [b1, b2, wide, aside];

  it("takes the nearest control in the direction", () => {
    expect(pick(from, candidates, "right")).toBe(0);
    expect(pick(b1, [from, b2, wide], "left")).toBe(0);
  });

  it("prefers the control straight ahead over a closer one aside", () => {
    expect(pick(from, candidates, "down")).toBe(2);
  });

  it("finds nothing past the edge", () => {
    expect(pick(from, candidates, "up")).toBe(-1);
    expect(pick(from, candidates, "left")).toBe(-1);
  });

  it("never picks a control that does not start beyond the focused one", () => {
    // Overlapping the focused one to the right but starting left of it.
    expect(pick(box(100, 0), [box(50, 0, 200)], "right")).toBe(-1);
  });
});

describe("arrowUse", () => {
  it("keeps the arrows a field needs", () => {
    expect(arrowUse("text", "left")).toBe("native");
    expect(arrowUse("text", "down")).toBe("move");
    expect(arrowUse("select", "down")).toBe("native");
    expect(arrowUse("select", "right")).toBe("move");
    expect(arrowUse("number", "up")).toBe("native");
    expect(arrowUse("textarea", "down")).toBe("native");
    expect(arrowUse("control", "up")).toBe("move");
  });
});

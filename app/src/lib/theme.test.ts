import { describe, expect, it, vi } from "vitest";

const dataset: Record<string, string> = {};
const stored = new Map<string, string>();
vi.stubGlobal("document", { documentElement: { dataset } });
vi.stubGlobal("localStorage", {
  getItem: (key: string) => stored.get(key) ?? null,
  setItem: (key: string, value: string) => stored.set(key, value),
  removeItem: (key: string) => stored.delete(key),
});

const { applyTheme, isTheme, theme } = await import("./theme.svelte");

describe("theme", () => {
  it("is dark until the player picks another one", () => {
    expect(theme.value).toBe("dark");
    applyTheme();
    expect(dataset.theme).toBe("dark");
  });

  it("marks the document and remembers the choice", () => {
    theme.value = "light";
    expect(dataset.theme).toBe("light");
    expect(stored.get("rk.theme")).toBe("light");
    // The system's choice: no attribute, `prefers-color-scheme` decides.
    theme.value = "system";
    expect("theme" in dataset).toBe(false);
    theme.value = "dark";
    expect(dataset.theme).toBe("dark");
  });

  it("only accepts known themes from storage", () => {
    expect(isTheme("dark")).toBe(true);
    expect(isTheme("blue")).toBe(false);
    expect(isTheme(null)).toBe(false);
  });
});

// The launcher's colour theme, chosen in the Options window and kept in
// this computer's web storage, like the launcher language. Dark is the
// primary theme and the default: the system's choice is followed only when
// the player asks for it (Steam's Game Mode has no desktop to say "dark", so
// WebKitGTK reported light there).

export const THEMES = ["dark", "light", "system"] as const;
export type Theme = (typeof THEMES)[number];

const STORAGE_KEY = "rk.theme";

export function isTheme(value: string | null): value is Theme {
  return THEMES.some((theme) => theme === value);
}

function savedTheme(): Theme {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isTheme(saved)) return saved;
  } catch {
    // Storage unavailable: the default.
  }
  return "dark";
}

let current = $state<Theme>(savedTheme());

/** `data-theme` on the root element: absent follows `prefers-color-scheme`. */
export function applyTheme(): void {
  const root = document.documentElement;
  if (current === "system") delete root.dataset.theme;
  else root.dataset.theme = current;
}

export const theme = {
  get value(): Theme {
    return current;
  },
  set value(value: Theme) {
    current = value;
    applyTheme();
    try {
      localStorage.setItem(STORAGE_KEY, value);
    } catch {
      // Not persisted; the choice still applies to this session.
    }
  },
};

// Controller and arrow-key navigation (ADR 0033): the launcher opened from
// Steam Game Mode is driven with the Deck's controls only.
//
// - Arrow keys move the focus to the nearest control in that direction
//   (inside the open modal when there is one); Enter / Space press it
//   (native), Escape closes the modal (Modal.svelte).
// - The Gamepad API (standard mapping) does the same: D-pad / left stick
//   move, A presses, B is Escape, LB / RB change tab, LT / RT change game
//   version. Ctrl+PageUp / Ctrl+PageDown change tab from a keyboard too.
//
// Either path works alone: a Steam Input layout sending keys drives the
// arrows, the default "Gamepad" layout drives the Gamepad API. While a
// controller is in use the page has the class `nav-pad` (button hints show);
// A on a text field asks for Steam's on-screen keyboard.

export type Direction = "up" | "down" | "left" | "right";

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * Index of the box nearest to `from` in `direction`, or -1. A candidate must
 * start beyond `from`'s centre in that direction; the distance along the
 * direction counts once, the sideways offset (0 when they overlap) three
 * times, so the control straight ahead wins over a closer one aside.
 */
export function pick(from: Box, candidates: Box[], direction: Direction): number {
  const fx = (from.left + from.right) / 2;
  const fy = (from.top + from.bottom) / 2;
  let best = -1;
  let bestScore = Infinity;
  candidates.forEach((c, index) => {
    const cx = (c.left + c.right) / 2;
    const cy = (c.top + c.bottom) / 2;
    let along: number;
    let aside: number;
    switch (direction) {
      case "right":
        if (cx <= fx + 1 || c.left < from.left + 1) return;
        along = Math.max(0, c.left - from.right);
        aside = gap(from.top, from.bottom, c.top, c.bottom);
        break;
      case "left":
        if (cx >= fx - 1 || c.right > from.right - 1) return;
        along = Math.max(0, from.left - c.right);
        aside = gap(from.top, from.bottom, c.top, c.bottom);
        break;
      case "down":
        if (cy <= fy + 1 || c.top < from.top + 1) return;
        along = Math.max(0, c.top - from.bottom);
        aside = gap(from.left, from.right, c.left, c.right);
        break;
      case "up":
        if (cy >= fy - 1 || c.bottom > from.bottom - 1) return;
        along = Math.max(0, from.top - c.bottom);
        aside = gap(from.left, from.right, c.left, c.right);
        break;
    }
    const score = along + aside * 3;
    if (score < bestScore) {
      bestScore = score;
      best = index;
    }
  });
  return best;
}

/** Distance between two ranges on one axis, 0 when they overlap. */
function gap(a1: number, a2: number, b1: number, b2: number): number {
  if (b2 < a1) return a1 - b2;
  if (b1 > a2) return b1 - a2;
  return 0;
}

/** What the arrows do in a field: `native` keeps the field's own use. */
export function arrowUse(kind: string, direction: Direction): "native" | "move" {
  const vertical = direction === "up" || direction === "down";
  switch (kind) {
    case "textarea":
    case "editable":
      return "native";
    case "select":
    case "number":
      // Up / down change the value, left / right leave the field.
      return vertical ? "native" : "move";
    case "range":
    case "text":
      // Left / right move the caret or the slider, up / down leave it.
      return vertical ? "move" : "native";
    default:
      return "move";
  }
}

const FOCUSABLE =
  'button:not([disabled]), a[href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** The part of the page the focus may move in: the open modal, else the page. */
function scope(): ParentNode {
  const modals = document.querySelectorAll<HTMLElement>("body > .modal");
  return modals[modals.length - 1] ?? document;
}

function focusables(root: ParentNode): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => {
    if (el.closest("[inert], [aria-hidden='true']")) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0 && getComputedStyle(el).visibility !== "hidden";
  });
}

function kindOf(el: Element | null): string {
  if (!el) return "none";
  if (el instanceof HTMLTextAreaElement) return "textarea";
  if (el instanceof HTMLSelectElement) return "select";
  if (el instanceof HTMLElement && el.isContentEditable) return "editable";
  if (el instanceof HTMLInputElement) {
    switch (el.type) {
      case "number":
        return "number";
      case "range":
        return "range";
      case "checkbox":
      case "radio":
      case "button":
      case "submit":
      case "reset":
      case "color":
      case "file":
        return "control";
      default:
        return "text";
    }
  }
  return "control";
}

/** Shows the focus ring while the player moves with keys or a controller. */
function markKeyboard() {
  document.documentElement.classList.add("nav-keys");
}

function show(el: HTMLElement) {
  markKeyboard();
  el.focus({ preventScroll: true });
  el.scrollIntoView({ block: "nearest", inline: "nearest" });
}

/** Focus somewhere sensible when nothing in the scope has it: Play first. */
function focusDefault(root: ParentNode): boolean {
  const list = focusables(root);
  const preferred = list.find((el) => el.classList.contains("btn-play")) ?? list[0];
  if (!preferred) return false;
  show(preferred);
  return true;
}

/** Moves the focus one step; whether it moved. */
export function move(direction: Direction): boolean {
  const root = scope();
  const current = document.activeElement as HTMLElement | null;
  const inScope = current && current !== document.body && (root === document || (root as Node).contains(current));
  if (!inScope) return focusDefault(root);
  const list = focusables(root).filter((el) => el !== current);
  const index = pick(current.getBoundingClientRect(), list.map((el) => el.getBoundingClientRect()), direction);
  const target = list[index];
  if (!target) return false;
  show(target);
  return true;
}

/** A press of A: the focused control's own action. */
function press(ontext: () => void) {
  const root = scope();
  const current = document.activeElement as HTMLElement | null;
  if (!current || current === document.body || !(root === document || (root as Node).contains(current))) {
    focusDefault(root);
    return;
  }
  markKeyboard();
  if (current instanceof HTMLSelectElement) {
    // Opening the list needs a user gesture WebKit may not grant: up / down
    // change the value instead.
    try {
      (current as HTMLSelectElement & { showPicker?: () => void }).showPicker?.();
    } catch {
      /* not allowed here */
    }
    return;
  }
  const kind = kindOf(current);
  if (kind === "text" || kind === "number" || kind === "textarea") {
    ontext();
    return;
  }
  current.click();
}

/** A press of B: what Escape does (closes the modal, even when the focus
 * is outside it: the event must bubble through the modal element). */
function back() {
  const root = scope();
  const active = document.activeElement as HTMLElement | null;
  const target =
    root === document
      ? (active ?? document.body)
      : active && (root as Node).contains(active)
        ? active
        : (root as HTMLElement);
  target.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
}

/** Up / down on a select or a number field from the controller: change it. */
function step(el: Element | null, direction: Direction): boolean {
  const up = direction === "up";
  if (el instanceof HTMLSelectElement && (direction === "up" || direction === "down")) {
    const next = el.selectedIndex + (up ? -1 : 1);
    if (next < 0 || next >= el.options.length) return true;
    el.selectedIndex = next;
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }
  if (el instanceof HTMLInputElement && (el.type === "number" || el.type === "range")) {
    const vertical = direction === "up" || direction === "down";
    if (el.type === "number" ? !vertical : vertical) return false;
    try {
      if (up || direction === "right") el.stepUp();
      else el.stepDown();
    } catch {
      return true;
    }
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }
  return false;
}

/** Tab or game version change asked by a shoulder button or Ctrl+PageUp/Down. */
export type Switch = { kind: "tab" | "realm"; delta: 1 | -1 };

const KEYS: Record<string, Direction> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
};

/** Standard mapping buttons. */
const BUTTON = { a: 0, b: 1, lb: 4, rb: 5, lt: 6, rt: 7, up: 12, down: 13, left: 14, right: 15 };
const FIRST_REPEAT_MS = 380;
const REPEAT_MS = 110;

/**
 * Installs the keyboard and controller navigation; `onswitch` changes tab or
 * game version (not called while a modal is open), `ontext` runs when A is
 * pressed on a text field (the on-screen keyboard). Returns the cleanup.
 */
export function installNavigation(onswitch: (request: Switch) => void, ontext: () => void): () => void {
  const modalOpen = () => document.querySelector("body > .modal") !== null;

  const onkey = (event: KeyboardEvent) => {
    if (event.defaultPrevented || event.altKey || event.metaKey) return;
    if (event.ctrlKey) {
      if (event.key === "PageUp" || event.key === "PageDown") {
        if (modalOpen()) return;
        event.preventDefault();
        onswitch({ kind: "tab", delta: event.key === "PageUp" ? -1 : 1 });
      }
      return;
    }
    const direction = KEYS[event.key];
    if (!direction) return;
    if (arrowUse(kindOf(document.activeElement), direction) === "native") return;
    if (move(direction)) event.preventDefault();
  };
  const onpointer = () => document.documentElement.classList.remove("nav-keys", "nav-pad");

  // Controller: polled only while one is connected and the window has the focus.
  let frame = 0;
  const held = new Map<string, number>(); // control -> next time it fires
  const fire = (name: string, pressed: boolean, now: number, repeat: boolean, action: () => void) => {
    if (!pressed) {
      held.delete(name);
      return;
    }
    const next = held.get(name);
    if (next === undefined) {
      action();
      held.set(name, repeat ? now + FIRST_REPEAT_MS : Infinity);
    } else if (now >= next) {
      action();
      held.set(name, now + REPEAT_MS);
    }
  };
  const directionAction = (direction: Direction) => () => {
    if (!step(document.activeElement, direction)) move(direction);
  };
  const poll = (now: number) => {
    frame = 0;
    const pads = navigator.getGamepads?.().filter((p): p is Gamepad => !!p && p.connected) ?? [];
    if (pads.length === 0) {
      held.clear();
      return;
    }
    if (document.hasFocus()) {
      const pressed = (i: number) => pads.some((p) => p.buttons[i]?.pressed);
      const axis = (i: number) => pads.reduce((v, p) => (Math.abs(p.axes[i] ?? 0) > Math.abs(v) ? (p.axes[i] ?? 0) : v), 0);
      const [x, y] = [axis(0), axis(1)];
      const used = Math.abs(x) > 0.5 || Math.abs(y) > 0.5 || pads.some((p) => p.buttons.some((b) => b.pressed));
      if (used) document.documentElement.classList.add("nav-pad");
      fire("up", pressed(BUTTON.up) || y < -0.5, now, true, directionAction("up"));
      fire("down", pressed(BUTTON.down) || y > 0.5, now, true, directionAction("down"));
      fire("left", pressed(BUTTON.left) || x < -0.5, now, true, directionAction("left"));
      fire("right", pressed(BUTTON.right) || x > 0.5, now, true, directionAction("right"));
      fire("a", pressed(BUTTON.a), now, false, () => press(ontext));
      fire("b", pressed(BUTTON.b), now, false, back);
      const shoulder = (kind: Switch["kind"], delta: Switch["delta"]) => () => {
        if (!modalOpen()) onswitch({ kind, delta });
      };
      fire("lb", pressed(BUTTON.lb), now, false, shoulder("tab", -1));
      fire("rb", pressed(BUTTON.rb), now, false, shoulder("tab", 1));
      fire("lt", pressed(BUTTON.lt), now, false, shoulder("realm", -1));
      fire("rt", pressed(BUTTON.rt), now, false, shoulder("realm", 1));
    } else {
      held.clear();
    }
    frame = requestAnimationFrame(poll);
  };
  const onpad = () => {
    if (!frame) frame = requestAnimationFrame(poll);
  };

  window.addEventListener("keydown", onkey);
  window.addEventListener("pointerdown", onpointer, true);
  window.addEventListener("gamepadconnected", onpad);
  // A controller connected before the page loaded shows up at its first input.
  onpad();
  return () => {
    window.removeEventListener("keydown", onkey);
    window.removeEventListener("pointerdown", onpointer, true);
    window.removeEventListener("gamepadconnected", onpad);
    if (frame) cancelAnimationFrame(frame);
  };
}

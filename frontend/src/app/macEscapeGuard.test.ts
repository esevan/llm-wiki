import { describe, expect, it } from "vitest";
import { installMacEscapeGuard } from "./macEscapeGuard";

function press(key = "Escape", init: KeyboardEventInit = {}, target: EventTarget = document.body) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event.defaultPrevented;
}

describe("macOS Escape default guard", () => {
  it("suppresses only an otherwise-unused Escape on macOS and removes its listener", () => {
    const dispose = installMacEscapeGuard("MacIntel");
    try {
      expect(press()).toBe(true);
      expect(press("Enter")).toBe(false);
      expect(press("Escape", { isComposing: true })).toBe(false);
    } finally { dispose(); }
    expect(press()).toBe(false);
  });
  it("allows component handlers before blocking the browser default", () => {
    const dispose = installMacEscapeGuard("MacIntel");
    const menu = document.createElement("div");
    document.body.append(menu);
    let called = 0;
    menu.addEventListener("keydown", (event) => { called += 1; event.preventDefault(); event.stopPropagation(); });
    try {
      expect(press("Escape", {}, menu)).toBe(true);
      expect(called).toBe(1);
    } finally { menu.remove(); dispose(); }
  });
  it("preserves native dialog cancellation and non-macOS keys", () => {
    const dialog = document.createElement("dialog");
    dialog.setAttribute("open", "");
    document.body.append(dialog);
    const dispose = installMacEscapeGuard("MacIntel");
    try { expect(press()).toBe(false); }
    finally { dialog.remove(); dispose(); }
    const nonMac = installMacEscapeGuard("Win32");
    try { expect(press()).toBe(false); }
    finally { nonMac(); }
  });
});

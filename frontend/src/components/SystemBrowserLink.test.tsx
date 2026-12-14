import { invoke } from "@tauri-apps/api/core";
import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { SystemBrowserLink } from "./SystemBrowserLink";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const url = "https://example.test/path?q=a%20b&mode=view#result";
beforeEach(() => {
  document.documentElement.lang = "en";
  vi.mocked(invoke).mockReset().mockResolvedValue(undefined);
});
afterEach(() => { delete window.__TAURI_INTERNALS__; });

it("hands desktop clicks to native and prevents WebView navigation", () => {
  window.__TAURI_INTERNALS__ = {};
  render(<SystemBrowserLink href={url}>Website</SystemBrowserLink>);
  const link = screen.getByRole("link", { name: "Website" });
  for (const event of [
    createEvent.click(link, { cancelable: true }),
    createEvent.click(link, { cancelable: true, metaKey: true }),
    new MouseEvent("auxclick", { button: 1, bubbles: true, cancelable: true }),
  ]) {
    expect(fireEvent(link, event)).toBe(false);
    expect(event.defaultPrevented).toBe(true);
  }
  expect(invoke).toHaveBeenCalledTimes(3);
  expect(invoke).toHaveBeenLastCalledWith("open_in_system_browser", { url });
});

it("keeps the current screen and shows a message if the native launch fails", async () => {
  window.__TAURI_INTERNALS__ = {};
  vi.mocked(invoke).mockRejectedValueOnce(new Error("no handler"));
  render(<SystemBrowserLink href={url}>Website</SystemBrowserLink>);
  expect(fireEvent.click(screen.getByRole("link", { name: "Website" }))).toBe(false);
  expect(await screen.findByRole("status")).toHaveTextContent("Could not open the default browser.");
});

it("uses a safe normal link in the browser-only build", () => {
  render(<SystemBrowserLink href={url}>Website</SystemBrowserLink>);
  const link = screen.getByRole("link", { name: "Website" });
  expect(link).toHaveAttribute("target", "_blank");
  expect(link).toHaveAttribute("rel", "noopener noreferrer");
  expect(invoke).not.toHaveBeenCalled();
});

it("keeps local headings and does not link to unsupported destinations", () => {
  render(<>
    <SystemBrowserLink href="#heading">Heading</SystemBrowserLink>
    <SystemBrowserLink href="javascript:alert(1)">Unsafe</SystemBrowserLink>
    <SystemBrowserLink href="//example.test">Relative</SystemBrowserLink>
    <SystemBrowserLink href="https://user:pass@example.test">Credentialed</SystemBrowserLink>
  </>);
  expect(screen.getAllByRole("link")).toHaveLength(1);
  expect(screen.getByRole("link", { name: "Heading" })).toHaveAttribute("href", "#heading");
  expect(invoke).not.toHaveBeenCalled();
});

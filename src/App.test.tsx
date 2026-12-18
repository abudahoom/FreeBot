// @vitest-environment jsdom
import { it, vi, expect, afterEach, beforeEach } from "vitest";
import {
  cleanup,
  screen,
  render,
  fireEvent,
  waitFor,
} from "@testing-library/react";
import { api, type Thread } from "./features/threads/api";
import { App } from "./App";
const initial: Thread = {
  id: 1,
  title: "New thread",
  private: false,
  pinned: false,
  unread: false,
  updated: 1,
  messages: [],
};
beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addListener: () => {},
    removeListener: () => {},
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.spyOn(api, "usage").mockResolvedValue([]);
  vi.spyOn(api, "routing").mockResolvedValue([
    {
      provider: "opencode",
      enabled: true,
      key: false,
      ready: true,
      model: "deepseek-v4.1-flash-free",
      cooldown: 0,
      used: null,
      resets: null,
      checked: null,
      secondary: null,
      secondary_reset: null,
    },
  ]);
  vi.spyOn(api, "threads").mockResolvedValue([initial]);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
it("locks the composer, hides starters and prevents submission in a private thread", async () => {
  const send = vi.spyOn(api, "send");
  vi.spyOn(api, "change").mockImplementation(async () => {
    vi.mocked(api.threads).mockResolvedValue([{ ...initial, private: true }]);
  });
  render(<App />);
  fireEvent.click(await screen.findByRole("switch", { name: "Private" }));
  await screen.findByText("Paused: no private-safe provider");
  const input = screen.getByRole("textbox", {
    name: "Message Nova",
  }) as HTMLTextAreaElement;
  expect(input.disabled).toBe(true);
  expect(screen.queryByText("Explain code")).toBeNull();
  fireEvent.keyDown(input, { key: "Enter" });
  expect(send).not.toHaveBeenCalled();
});
it("navigates via rail keys and focuses search", async () => {
  render(<App />);
  await screen.findByText("Message Nova");
  for (const [i, p] of [
    "Dashboard",
    "Workflows",
    "Schedules",
    "Usage",
    "Library",
    "Providers",
  ].entries()) {
    fireEvent.keyDown(document, { ctrlKey: true, key: String(i + 2) });
    expect(screen.getByRole("heading", { name: p })).toBeTruthy();
  }
  fireEvent.keyDown(document, { ctrlKey: true, key: "8" });
  expect(screen.getByText("Provider settings")).toBeTruthy();
  fireEvent.keyDown(document, { ctrlKey: true, key: "1" });
  await screen.findByText("Message Nova");
  fireEvent.keyDown(document, {
    ctrlKey: true,
    shiftKey: true,
    key: "&",
    code: "Digit7",
  });
  expect(screen.getByRole("heading", { name: "Providers" })).toBeTruthy();
  fireEvent.keyDown(document, { ctrlKey: true, key: "k" });
  await waitFor(() =>
    expect(document.activeElement).toBe(
      screen.getByLabelText("Search threads"),
    ),
  );
});
it("preserves a draft and blocks sending while offline", async () => {
  const send = vi.spyOn(api, "send");
  render(<App />);
  const area = (await screen.findByRole("textbox", {
    name: "Message Nova",
  })) as HTMLTextAreaElement;
  fireEvent.change(area, { target: { value: "hi" } });
  const online = vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
  fireEvent(window, new Event("offline"));
  fireEvent.keyDown(area, { key: "Enter" });
  expect(area.value).toBe("hi");
  expect(send).not.toHaveBeenCalled();
  expect(screen.getByText(/You’re offline/)).toBeTruthy();
  online.mockRestore();
});

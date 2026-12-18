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
import * as team from "./features/team/team";
it("sends a selected handoff only after submitting from Tools", async () => {
  vi.spyOn(team, "loadTeam").mockResolvedValue({
    ...team.empty,
    agents: [team.nova, { ...team.nova, id: 2, name: "Iris" }],
  });
  const send = vi.spyOn(api, "send").mockResolvedValue(undefined);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Tools" }));
  fireEvent.click(await screen.findByText("Iris"));
  expect(screen.getByText("Ask Iris")).toBeTruthy();
  expect(send).not.toHaveBeenCalled();
  fireEvent.change(screen.getByRole("textbox", { name: "Message Nova" }), {
    target: { value: "Edit" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send message" }));
  await waitFor(() =>
    expect(send.mock.calls[0][1].task).toEqual({ kind: "handoff", agent: 2 }),
  );
});
it("shows the exact action and never approves by default", async () => {
  const decide = vi.spyOn(api, "decide").mockResolvedValue(undefined);
  vi.spyOn(api, "send").mockImplementation(
    async (_id, _input, _delta, event) => {
      event?.({
        kind: "permission",
        run: -12,
        detail: "Write project/notes.md",
      });
      await new Promise(() => {});
    },
  );
  render(<App />);
  fireEvent.change(
    await screen.findByRole("textbox", { name: "Message Nova" }),
    { target: { value: "Write" } },
  );
  fireEvent.click(screen.getByRole("button", { name: "Send message" }));
  await screen.findByText("Write project/notes.md");
  expect(decide).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Deny"));
  expect(decide).toHaveBeenCalledWith(-12, false);
});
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

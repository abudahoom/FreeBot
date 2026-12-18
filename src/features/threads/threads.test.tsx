// @vitest-environment jsdom
import { render, cleanup } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { Markdown } from "./Markdown";
import { Session } from "./session";
import { api, blank, matches, type Thread } from "./api";
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});
const mock = () =>
  new Session(
    1,
    () => {},
    async () => {},
  );
it("blocks scripts, remote resources and links in Markdown", () => {
  const content =
    "![remote](https://example.org/secret.png) [x](javascript:alert(1))\n\n<script>window.bad=true</script>\n\n<img src=x onerror=alert(1)>";
  const { container } = render(<Markdown text={content} />);
  expect(
    container.querySelector(
      "img,script,a,iframe,object,video,source,[src],[href]",
    ),
  ).toBeNull();
  expect(container.textContent).toContain("Image blocked");
});
it("does not drop text or files when offline", async () => {
  const s = mock();
  vi.spyOn(api, "send").mockRejectedValue("Can't reach Gemini");
  const data = { text: "hi", file: { name: "notes.md", text: "hello" } };
  s.edit(data);
  await s.submit();
  expect(s.draft).toEqual(data);
  expect(s.mood).toBe("error");
  expect(s.current).toBeNull();
});
it("queues turns in order and displays partial text", async () => {
  const s = mock();
  let finish!: () => void;
  const send = vi
    .spyOn(api, "send")
    .mockImplementationOnce(
      (_, __, delta) =>
        new Promise<void>((r) => {
          delta("hello");
          finish = r;
        }),
    )
    .mockResolvedValue(undefined);
  s.edit({ ...blank, text: "one" });
  const active = s.submit();
  expect(s.mood).toBe("thinking");
  expect(s.partial).toBe("hello");
  s.edit({ ...blank, text: "two" });
  await s.submit();
  expect(send).toHaveBeenCalledTimes(1);
  finish();
  await active;
  expect(send.mock.calls.map((c) => c[1].text)).toEqual(["one", "two"]);
  expect(s.mood).toBe("done");
});
it("refreshes provider availability after a refused first message without losing it", async () => {
  const refresh = vi.fn().mockResolvedValue(undefined);
  const s = new Session(1, () => {}, refresh);
  vi.spyOn(api, "send").mockRejectedValueOnce(
    "Rate limited. OpenCode has limited anonymous access.",
  );
  s.edit({ ...blank, text: "Hello" });
  await s.submit();
  expect(s.draft.text).toBe("Hello");
  expect(refresh).toHaveBeenCalledOnce();
  expect(s.mood).toBe("rate_limited");
});
it("a retry sends the failed draft before any queued turns", async () => {
  const s = mock();
  const send = vi
    .spyOn(api, "send")
    .mockRejectedValueOnce("Rate limited")
    .mockResolvedValue(undefined);
  s.edit({ ...blank, text: "first" });
  await s.submit();
  expect(s.mood).toBe("rate_limited");
  s.queue.push({ ...blank, text: "second" });
  await s.retry();
  expect(send.mock.calls.map((c) => c[1].text)).toEqual([
    "first",
    "first",
    "second",
  ]);
});
it("searches messages and titles", () => {
  const t = { title: "Plan", messages: [{ text: "Hello" }] } as Thread;
  expect(matches(t, "hello")).toBe(true);
  expect(matches(t, " PLAN ")).toBe(true);
  expect(matches(t, "other")).toBe(false);
});

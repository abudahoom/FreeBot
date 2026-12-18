import { expect, it } from "vitest";
import { moodFor, moods } from "./state";
it("resolves all combinations of run flags by priority", () => {
  for (let bits = 0; bits < 128; bits++) {
    const flags = Object.fromEntries(
      moods.map((m, i) => [m, !!(bits & (1 << i))]),
    );
    const order = [
      "rate_limited",
      "error",
      "approval",
      "working",
      "thinking",
      "done",
      "idle",
    ];
    expect(moodFor(flags)).toBe(order.find((k) => flags[k]) ?? "idle");
  }
});

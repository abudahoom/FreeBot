// @vitest-environment jsdom
import { expect, it, vi, afterEach } from "vitest";
import { screen, render, fireEvent, cleanup } from "@testing-library/react";
import { Picker, Ring } from "./Providers";
import models from "../../models.json";
import type { Route } from "../threads/api";
const r: Route = {
  provider: "opencode",
  model: models[1].id,
  ready: true,
  enabled: true,
  cooldown: 0,
  key: false,
  used: null,
  secondary: null,
  checked: null,
  resets: null,
  secondary_reset: null,
};
afterEach(cleanup);
it("shows all ten free variants and saves the exact ID", () => {
  const choose = vi.fn();
  render(
    <Picker
      routes={[r]}
      selected={null}
      choose={choose}
      disabled={false}
      manage={() => {}}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: /DeepSeek/ }));
  expect(screen.getAllByText("Free")).toHaveLength(11);
  for (const model of models.filter((m) => m.provider === "opencode"))
    expect(screen.getByTitle(model.id)).toBeTruthy();
  fireEvent.change(screen.getByPlaceholderText("Search models"), {
    target: { value: "flint" },
  });
  fireEvent.click(screen.getByTitle("flint-v1.1-free"));
  expect(choose).toHaveBeenCalledWith("flint-v1.1-free");
});
it("uses unknown for missing or expired readings", () => {
  const { rerender } = render(<Ring route={r} />);
  expect(screen.getByLabelText("Usage unknown")).toBeTruthy();
  rerender(<Ring route={{ ...r, used: 84, resets: Date.now() - 1000 }} />);
  expect(screen.getByLabelText("Usage unknown")).toBeTruthy();
  rerender(<Ring route={{ ...r, used: 84, resets: Date.now() + 300000 }} />);
  expect(screen.getByLabelText("84% used")).toBeTruthy();
});

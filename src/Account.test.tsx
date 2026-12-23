// @vitest-environment jsdom
import { vi, expect, it, beforeEach, afterEach } from "vitest";
import {
  cleanup,
  screen,
  fireEvent,
  render,
  waitFor,
} from "@testing-library/react";
import { Account } from "./Account";
import { invoke } from "@tauri-apps/api/core";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  localStorage.clear();
  vi.mocked(invoke).mockReset();
});
afterEach(cleanup);
it("guest never requests a code", async () => {
  vi.mocked(invoke).mockResolvedValue({
    signed: false,
    email: false,
    phone: false,
  });
  render(
    <Account signed={false} onOpen={vi.fn()} onChange={vi.fn()} status="" />,
  );
  fireEvent.click(screen.getByText("Sign in"));
  await screen.findByText(/isn’t connected in this build/);
  fireEvent.click(screen.getByText("Continue as guest"));
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(localStorage.getItem("freebot.guest")).toBe("yes");
});
it.each([
  ["email", "demo@example.com"],
  ["phone", "+12025550123"],
])("verifies %s before creating a sync thread", async (method, contact) => {
  const open = vi.fn().mockResolvedValue(undefined);
  vi.mocked(invoke)
    .mockResolvedValueOnce({ signed: false, email: true, phone: true })
    .mockResolvedValueOnce(null)
    .mockResolvedValueOnce(null)
    .mockResolvedValueOnce(9);
  render(<Account signed={false} onOpen={open} onChange={vi.fn()} status="" />);
  fireEvent.click(screen.getByText("Sign in"));
  await waitFor(() =>
    expect(
      (screen.getByText("Continue with " + method) as HTMLButtonElement)
        .disabled,
    ).toBe(false),
  );
  fireEvent.click(screen.getByText("Continue with " + method));
  fireEvent.change(screen.getByLabelText(method), {
    target: { value: contact },
  });
  fireEvent.click(screen.getByText("Send code"));
  fireEvent.change(await screen.findByLabelText("One-time code"), {
    target: { value: "012345" },
  });
  expect(open).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Verify and sign in"));
  await waitFor(() => expect(open).toHaveBeenCalledWith(9));
  expect(invoke).toHaveBeenCalledWith("account", {
    action: { kind: "verify", contact, code: "012345" },
  });
});

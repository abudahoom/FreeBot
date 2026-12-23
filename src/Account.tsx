import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Cloud,
  Mail,
  Smartphone,
  Orbit,
  Trash2,
  X,
  ArrowRight,
  UserRound,
} from "lucide-react";
import "./account.css";
type Options = { email: boolean; phone: boolean; signed: boolean };
type Saved = { chat_id: string; title: string; updated: number };
export const account = <T,>(
  kind: string,
  params: Record<string, unknown> = {},
) => invoke<T>("account", { action: { kind, ...params } });
export function Account({
  onOpen,
  onChange,
  signed,
  status,
}: {
  onOpen: (id: number) => Promise<void>;
  onChange: (v: boolean) => void;
  signed: boolean;
  status: string;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [options, setOptions] = useState<Options>();
  const [method, setMethod] = useState<"email" | "phone">();
  const [contact, setContact] = useState("");
  const [sent, setSent] = useState(false);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState<Saved[]>([]);
  const [deleting, confirm] = useState("");
  const [wait, seconds] = useState(0);
  function reset() {
    setMethod(undefined);
    setContact("");
    setCode("");
    setSent(false);
    setError("");
    confirm("");
    setSaved([]);
  }
  function close() {
    dialog.current?.close();
    reset();
  }
  async function run(f: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await f();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function list() {
    setSaved(await account<Saved[]>("list"));
  }
  function show() {
    dialog.current?.showModal();
    void run(async () => {
      const opts = await account<Options>("options");
      setOptions(opts);
      onChange(opts.signed);
      if (opts.signed) await list();
    });
  }
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    if (localStorage.getItem("freebot.guest") === "yes") return;
    dialog.current?.showModal();
    account<Options>("options")
      .then((o) => {
        setOptions(o);
        onChange(o.signed);
        if (o.signed) void run(list);
      })
      .catch(() =>
        setError(
          "Account options unavailable. You can still continue as guest.",
        ),
      );
  }, [onChange]);
  useEffect(() => {
    if (wait > 0) {
      const timer = setTimeout(() => seconds(wait - 1), 1000);
      return () => clearTimeout(timer);
    }
  }, [wait]);
  async function send() {
    await account("send", { contact: contact.trim() });
    setCode("");
    setSent(true);
    seconds(60);
  }
  async function verify() {
    await account("verify", { contact: contact.trim(), code });
    localStorage.removeItem("freebot.guest");
    onChange(true);
    reset();
    const id = await account<number>("new");
    await onOpen(id);
    close();
  }
  return (
    <>
      <button
        className="accountButton"
        onClick={show}
        title="Account and saved chats"
      >
        {signed ? <Cloud /> : <UserRound />}
        {signed ? status : "Sign in"}
      </button>
      <dialog
        className="accountPanel"
        ref={dialog}
        onCancel={(e) => {
          if (busy) e.preventDefault();
          else reset();
        }}
        onKeyDown={(e) => e.stopPropagation()}
      >
        <div className="row">
          <Orbit className="orbit" /> <strong>FreeBot</strong>
          <button
            disabled={busy}
            className="ml-auto"
            aria-label="Close account"
            onClick={close}
          >
            <X />
          </button>
        </div>
        {signed ? (
          <>
            <h2>Saved chats</h2>
            <p>
              New text chats save while signed in. Private chats, threads with
              files and existing local chats stay on this PC. Opening a saved
              chat creates a local copy.
            </p>
            <div className="cloudList">
              {!busy && !error && !saved.length && <p>No saved chats yet.</p>}
              {saved.map((c) => (
                <div className="row" key={c.chat_id}>
                  <button
                    disabled={busy}
                    onClick={() =>
                      void run(async () => {
                        await onOpen(
                          await account<number>("restore", { key: c.chat_id }),
                        );
                        close();
                      })
                    }
                  >
                    <span className="truncate">{c.title}</span>
                    <small>{new Date(c.updated).toLocaleDateString()}</small>
                  </button>
                  {deleting === c.chat_id ? (
                    <>
                      <button disabled={busy} onClick={() => confirm("")}>
                        Cancel
                      </button>
                      <button
                        className="danger"
                        disabled={busy}
                        onClick={() =>
                          void run(async () => {
                            await account("delete", { key: c.chat_id });
                            confirm("");
                            await list();
                          })
                        }
                      >
                        Delete cloud copy
                      </button>
                    </>
                  ) : (
                    <button
                      aria-label={"Delete cloud copy of " + c.title}
                      disabled={busy}
                      onClick={() => confirm(c.chat_id)}
                    >
                      <Trash2 />
                    </button>
                  )}
                </div>
              ))}
            </div>
            <p>
              Signing out or deleting a cloud copy leaves local chats and AI
              connections on this Windows account.
            </p>
            <div className="row">
              <button disabled={busy} onClick={() => void run(list)}>
                Refresh
              </button>
              <button
                disabled={busy}
                className="ml-auto"
                onClick={() =>
                  void run(async () => {
                    await account("logout");
                    onChange(false);
                    reset();
                  })
                }
              >
                Sign out
              </button>
            </div>
          </>
        ) : method ? (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void run(sent ? verify : send);
            }}
          >
            <h2>
              {sent
                ? "Enter your code"
                : method === "email"
                  ? "What’s your email?"
                  : "What’s your number?"}
            </h2>
            {sent ? (
              <>
                <p>Check {contact} for your one-time code.</p>
                <input
                  aria-label="One-time code"
                  key="code"
                  autoFocus
                  required
                  autoComplete="one-time-code"
                  inputMode="numeric"
                  pattern="[0-9]{6,10}"
                  maxLength={10}
                  placeholder="One-time code"
                  value={code}
                  onChange={(e) => setCode(e.target.value)}
                />
              </>
            ) : (
              <>
                <p>
                  We’ll send you a one-time code to sign in or create an
                  account.
                </p>
                <input
                  key="contact"
                  autoFocus
                  required
                  aria-label={method}
                  type={method === "email" ? "email" : "tel"}
                  placeholder={
                    method === "email" ? "you@example.com" : "+1 202 555 0123"
                  }
                  value={contact}
                  onChange={(e) =>
                    setContact(
                      method === "phone"
                        ? e.target.value.replace(/[ ()-]/g, "")
                        : e.target.value,
                    )
                  }
                />
              </>
            )}
            <button className="entry primaryAction" disabled={busy}>
              {busy
                ? "Please wait…"
                : sent
                  ? "Verify and sign in"
                  : "Send code"}
              <ArrowRight />
            </button>
            <div className="row">
              <button type="button" disabled={busy} onClick={reset}>
                Back
              </button>
              {sent && (
                <button
                  type="button"
                  className="ml-auto"
                  disabled={busy || wait > 0}
                  onClick={() => void run(send)}
                >
                  {wait ? "Resend in " + wait + "s" : "Resend code"}
                </button>
              )}
            </div>
          </form>
        ) : (
          <>
            <h2>Welcome to FreeBot</h2>
            <p>
              Sign in to save new text chats across devices. Anyone with access
              to this Windows account can still read local copies.
            </p>
            <button
              disabled={busy || !options?.email}
              className="entry primaryAction"
              onClick={() => setMethod("email")}
            >
              <Mail />
              Continue with email
            </button>
            <button
              disabled={busy || !options?.phone}
              className="entry"
              onClick={() => setMethod("phone")}
            >
              <Smartphone />
              Continue with phone
            </button>
            {options && !options.phone && (
              <p>
                {options.email
                  ? "SMS delivery isn’t connected yet."
                  : "Cloud sign-in isn’t connected in this build."}
              </p>
            )}
            <button
              className="entry guest"
              disabled={busy}
              onClick={() => {
                localStorage.setItem("freebot.guest", "yes");
                close();
              }}
            >
              Continue as guest <ArrowRight />
            </button>
            <p>
              Guest history stays on this PC. AI providers are connected
              separately. Private chats and chats with files stay out of sync.
            </p>
          </>
        )}
        {error && <p role="alert">{error}</p>}
      </dialog>
    </>
  );
}

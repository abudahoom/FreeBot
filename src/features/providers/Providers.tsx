import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  KeyRound,
  RefreshCw,
  GripVertical,
  LoaderCircle,
  Search,
  Settings2,
  ArrowLeft,
  Layers,
} from "lucide-react";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import claude from "@lobehub/icons-static-svg/icons/claude-color.svg";
import gemini from "@lobehub/icons-static-svg/icons/gemini-color.svg";
import opencode from "@lobehub/icons-static-svg/icons/opencode.svg";
import ollama from "@lobehub/icons-static-svg/icons/ollama.svg";
import models from "../../models.json";
import { api, type Route, type Sample } from "../threads/api";
const providers: Record<string, string> = {
  opencode: "OpenCode",
  ollama: "Ollama",
  codex: "ChatGPT",
  gemini: "Google Gemini",
  claude: "Claude",
};
export const label = (id?: string | null) =>
  models.find((m) => m.id === id)?.name ?? id ?? "Automatic";
const tier = (p: string) =>
  p === "ollama"
    ? "Local"
    : p === "codex"
      ? "Plan"
      : p === "claude"
        ? "Paid"
        : p === "gemini"
          ? "Free tier"
          : "Free";
const logos: Record<string, string> = {
  codex: openai,
  claude,
  gemini,
  opencode,
  ollama,
};
const filterKey = "freebot.hiddenProviders.v1";
function readHidden(): string[] {
  try {
    const ids: unknown = JSON.parse(localStorage.getItem(filterKey) ?? "[]");
    return Array.isArray(ids)
      ? Object.keys(providers).filter((p) => ids.includes(p))
      : [];
  } catch {
    return [];
  }
}
const desc: Record<string, string> = {
  ollama:
    "Run an installed model on this PC without a cloud quota. Select it in a thread to keep new messages local. No automatic downloads.",
  opencode:
    "Anonymous access can be limited on your first message. Add a Zen key or enable a backup. Models may train on prompts. Avoid confidential data.",
  gemini:
    "Use a free Google AI Studio project with billing disabled. Google may use free-tier prompts for training.",
  codex:
    "Sign in through your browser using the installed Codex CLI. This changes the CLI login on this PC. Enable ChatGPT to use your plan. Additional credits may apply.",
  claude:
    "Uses your Anthropic API key. Every paid request needs approval. Claude subscription credentials are not used.",
};
function Mark({ p }: { p: string }) {
  return (
    <span className={"mark " + p}>
      {logos[p] ? <img src={logos[p]} alt="" /> : <Layers />}
    </span>
  );
}
export function Picker({
  routes,
  selected,
  choose,
  manage,
  disabled,
}: {
  routes: Route[];
  selected: string | null;
  choose: (id: string | null) => void;
  manage: () => void;
  disabled: boolean;
}) {
  const [, clock] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => clock((v) => v + 1), 30000);
    return () => clearInterval(timer);
  }, []);
  const [open, set] = useState(false),
    [q, search] = useState("");
  const show =
    selected ??
    routes.find((r) => r.ready && r.enabled && r.cooldown <= Date.now())
      ?.model ??
    routes.find((r) => r.enabled && r.ready)?.model;
  const found = models.find((m) => m.id === show);
  const [hidden, hide] = useState(readHidden);
  function toggle(p: string) {
    const next = hidden.includes(p)
      ? hidden.filter((id) => id !== p)
      : [...hidden, p];
    hide(next);
    try {
      localStorage.setItem(filterKey, JSON.stringify(next));
    } catch {
      /* Session only when storage is unavailable. */
    }
  }
  const list = models.filter(
    (m) =>
      !hidden.includes(m.provider) &&
      (
        m.name +
        " " +
        m.id +
        " " +
        providers[m.provider] +
        " " +
        tier(m.provider) +
        (m.provider === "claude" ? " Anthropic" : "")
      )
        .toLowerCase()
        .includes(q.trim().toLowerCase()),
  );
  useEffect(() => {
    function esc(e: KeyboardEvent) {
      if (e.key === "Escape") set(false);
    }
    document.addEventListener("keydown", esc);
    return () => document.removeEventListener("keydown", esc);
  }, []);
  function pick(id: string | null) {
    set(false);
    choose(id);
  }
  return (
    <div className="relative">
      <button
        className="model"
        disabled={disabled}
        aria-expanded={open}
        onClick={() => {
          set(!open);
          search("");
        }}
      >
        <Mark p={found?.provider ?? ""} />
        <b className="truncate">{label(show)}</b>
        {!selected && found && <span>· Auto</span>}
        <ChevronDown />
      </button>
      {open && (
        <>
          <div className="scrim clear" onClick={() => set(false)} />
          <motion.div
            role="dialog"
            aria-label="Choose a model"
            initial={{ opacity: 0, scale: 0.96 }}
            animate={{ opacity: 1, scale: 1 }}
            transition={{ type: "spring", stiffness: 400, damping: 30 }}
            className="popup modelList"
          >
            <label className="row">
              <Search />
              <input
                autoFocus
                value={q}
                onChange={(e) => search(e.target.value)}
                placeholder="Search models"
              />
            </label>
            <div
              className="providerFilters"
              role="group"
              aria-label="Visible providers"
            >
              {Object.entries(providers).map(([p, name]) => (
                <button
                  key={p}
                  aria-pressed={!hidden.includes(p)}
                  title={
                    (hidden.includes(p) ? "Show " : "Hide ") + name + " models"
                  }
                  onClick={() => toggle(p)}
                >
                  <Mark p={p} />
                  {name}
                </button>
              ))}
            </div>
            {hidden.length > 0 && (
              <p className="filterNote">
                Hidden here only. To stop automatic use, disable the provider in
                settings.
              </p>
            )}
            <div className="scroll">
              {!q && (
                <button onClick={() => pick(null)}>
                  <i className={!selected ? "chosen" : ""} />
                  Automatic <small>Use fallback order</small>
                </button>
              )}
              {list.map((m) => {
                const r = routes.find((r) => r.provider === m.provider);
                const available =
                  r?.enabled &&
                  r.ready &&
                  (m.provider !== "ollama" || r.local_models?.includes(m.id));
                return (
                  <button
                    key={m.id}
                    title={m.id}
                    onClick={() => (available ? pick(m.id) : manage())}
                  >
                    <i className={selected === m.id ? "chosen" : ""} />
                    <Mark p={m.provider} />
                    <span className="modelIdentity">
                      <b>{m.name}</b>
                      <span>{providers[m.provider]}</span>
                    </span>
                    <span className={"cost " + m.provider}>
                      {tier(m.provider)}
                    </span>
                    {!available ? (
                      <small>Set up</small>
                    ) : (
                      r.cooldown > Date.now() && (
                        <small>
                          Wait · {Math.ceil((r.cooldown - Date.now()) / 60000)}m
                        </small>
                      )
                    )}
                  </button>
                );
              })}
              {!list.length && <p className="p-4">No matching models</p>}
            </div>
            <button onClick={manage}>
              <Settings2 />
              Manage providers
            </button>
          </motion.div>
        </>
      )}
    </div>
  );
}
type Screen = { routes: Route[]; refresh: () => Promise<void> };
function ProviderCard({
  r,
  refresh,
  change,
}: {
  r: Route;
  refresh: Screen["refresh"];
  change: (v: Partial<Route>) => Promise<void>;
}) {
  const [edit, set] = useState(false),
    [check, confirm] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState(false),
    [msg, status] = useState(""),
    [remove, ask] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const p = r.provider;
  async function login() {
    wait(true);
    fail(false);
    status("Complete ChatGPT sign-in in your browser.");
    try {
      await invoke("chatgpt_login");
      await refresh();
      status(
        r.enabled
          ? "ChatGPT connected."
          : "Signed in. Turn on ChatGPT to use your plan.",
      );
    } catch (e) {
      fail(true);
      status(String(e));
    } finally {
      wait(false);
    }
  }
  async function act(kind: "save" | "test" | "remove") {
    wait(true);
    fail(false);
    status("");
    try {
      const action =
        kind === "save"
          ? { save: { key: field.current!.value, free_project: check } }
          : kind;
      await api.credential(p, action);
      if (kind === "save" && !r.enabled) await change({ enabled: true });
      await refresh();
      set(false);
      ask(false);
      confirm(false);
      status(
        kind === "test"
          ? p === "opencode"
            ? r.cooldown > Date.now()
              ? "Listed, but access is still limited. Wait for reset or use a different provider."
              : "Model listed. Generation quota is checked on send."
            : p === "ollama"
              ? "Model installed on this PC."
              : p === "codex"
                ? "ChatGPT login verified. Limits refreshed."
                : "Model access verified."
          : kind === "save"
            ? "Saved in Windows Credential Manager."
            : "Key removed.",
      );
    } catch (e) {
      fail(true);
      status(String(e));
      await refresh();
    } finally {
      wait(false);
      if (field.current) field.current.value = "";
    }
  }
  return (
    <section className="pCard">
      <div className="row">
        <Mark p={p} />
        <strong>{providers[p]}</strong>
        <span className={"cost " + p}>{tier(p)}</span>
        <button
          role="switch"
          aria-label={"Enable " + providers[p]}
          aria-checked={r.enabled}
          className="toggle ml-auto"
          onClick={() => change({ enabled: !r.enabled })}
        >
          <i />
        </button>
      </div>
      <p>{desc[p]}</p>
      {p === "opencode" || p === "ollama" || p === "claude" ? (
        <select
          value={r.model}
          aria-label={providers[p] + " default model"}
          onChange={(e) => change({ model: e.target.value })}
        >
          {models
            .filter((m) => m.provider === p)
            .map((m) => (
              <option key={m.id} value={m.id}>
                {m.name} ·{" "}
                {p === "ollama"
                  ? r.local_models?.includes(m.id)
                    ? "Installed"
                    : "Not installed"
                  : tier(p)}
              </option>
            ))}
        </select>
      ) : (
        <div className="row muted">{label(r.model)}</div>
      )}
      <div className="row buttons">
        <span
          className={
            "dot " +
            (error || r.cooldown > Date.now()
              ? "bad"
              : r.ready && r.enabled
                ? "ok"
                : "")
          }
        />
        <small>
          {r.cooldown > Date.now()
            ? "Check again " +
              new Date(r.cooldown).toLocaleTimeString([], {
                hour: "2-digit",
                minute: "2-digit",
              })
            : p === "ollama"
              ? r.ready
                ? "On this PC"
                : "Install Ollama and the model"
              : p === "codex"
                ? r.ready
                  ? "CLI detected"
                  : "Install Codex CLI"
                : r.key
                  ? "Key saved"
                  : p === "opencode"
                    ? "Keyless access"
                    : "Key required"}
        </small>
        <button
          className="outlined ml-auto"
          disabled={busy || !r.ready}
          onClick={() => act("test")}
        >
          {busy ? <LoaderCircle className="animate-spin" /> : null}
          {p === "opencode" ? "Check catalog" : "Test"}
        </button>
        {p === "codex" && r.ready && (
          <button className="outlined" disabled={busy} onClick={login}>
            Sign in with ChatGPT
          </button>
        )}
        {p !== "codex" && p !== "ollama" && (
          <button
            className="outlined"
            onClick={() => {
              set(!edit);
              confirm(false);
              status("");
            }}
          >
            <KeyRound />
            {edit ? "Cancel" : r.key ? "Replace" : "Add key"}
          </button>
        )}
        {r.key && (
          <button className="danger" onClick={() => ask(!remove)}>
            Remove
          </button>
        )}
      </div>
      {remove && (
        <div className="row">
          Remove this saved key?
          <button onClick={() => ask(false)}>Cancel</button>
          <button className="danger" onClick={() => act("remove")}>
            Remove key
          </button>
        </div>
      )}
      {edit && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void act("save");
          }}
        >
          <input
            ref={field}
            type="password"
            autoComplete="off"
            placeholder={providers[p] + " API key"}
            aria-label={providers[p] + " API key"}
            required
            maxLength={256}
          />
          {p === "gemini" && (
            <label className="row">
              <input
                type="checkbox"
                checked={check}
                onChange={(e) => confirm(e.target.checked)}
              />
              Billing is disabled for this Google project.
            </label>
          )}
          <button
            disabled={busy || (p === "gemini" && !check)}
            className="primary"
          >
            Save key
          </button>
        </form>
      )}
      {msg && (
        <div role="status" className={error ? "danger" : "success"}>
          {msg}
        </div>
      )}
    </section>
  );
}
export function Providers({
  routes,
  refresh,
  back,
}: Screen & { back: () => void }) {
  const [error, fail] = useState("");
  async function save(list: Route[]) {
    try {
      fail("");
      await api.configure(list);
      await refresh();
    } catch (e) {
      fail(String(e));
    }
  }
  function move(i: number, j: number) {
    if (i < 0 || i >= routes.length || j < 0 || j >= routes.length) return;
    const list = [...routes];
    list.splice(j, 0, list.splice(i, 1)[0]);
    void save(list);
  }
  return (
    <div className="page scroll">
      <div>
        <div className="between">
          <h1>Providers</h1>
          <button className="outlined" onClick={back}>
            <ArrowLeft />
            Threads
          </button>
        </div>
        <p>
          Only enabled providers can receive your conversation. Private messages
          use only an enabled local Ollama model.
        </p>
        {error && (
          <div role="alert" className="danger">
            {error}
          </div>
        )}
        <div className="two">
          <aside>
            <h2>Fallback order</h2>
            {routes.map((r, i) => (
              <div
                className="order row"
                key={r.provider}
                draggable
                onDragStart={(e) =>
                  e.dataTransfer.setData("text/plain", r.provider)
                }
                onDragOver={(e) => e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  move(
                    routes.findIndex(
                      (s) =>
                        s.provider === e.dataTransfer.getData("text/plain"),
                    ),
                    i,
                  );
                }}
              >
                <GripVertical />
                <Mark p={r.provider} />
                <div className="flex-1">
                  {providers[r.provider]}
                  <small>
                    {!r.enabled
                      ? "Off"
                      : !r.ready
                        ? "Needs setup"
                        : r.cooldown > Date.now()
                          ? "Waiting for reset"
                          : r.provider === "claude"
                            ? "Ask each time"
                            : "Enabled"}
                  </small>
                </div>
                <button
                  title="Move up"
                  disabled={!i}
                  onClick={() => move(i, i - 1)}
                >
                  <ArrowUp />
                </button>
                <button
                  title="Move down"
                  disabled={i === routes.length - 1}
                  onClick={() => move(i, i + 1)}
                >
                  <ArrowDown />
                </button>
              </div>
            ))}
            <p>
              Drag to reorder. On a limit, FreeBot tries the next available
              provider with your conversation history. A selected local model
              never falls back to the cloud.
            </p>
          </aside>
          <div>
            {routes.map((r, i) => (
              <ProviderCard
                key={r.provider}
                r={r}
                refresh={refresh}
                change={(v) =>
                  save(routes.map((s, j) => (j === i ? { ...s, ...v } : s)))
                }
              />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
function percent(r: Route) {
  return r.resets && r.resets <= Date.now() ? null : r.used;
}
export function Ring({
  route: r,
  compact = false,
}: {
  route: Route;
  compact?: boolean;
}) {
  const pct = percent(r);
  return (
    <svg
      viewBox="0 0 44 44"
      width={compact ? 28 : 60}
      height={compact ? 28 : 60}
      aria-label={pct == null ? "Usage unknown" : pct + "% used"}
    >
      <circle
        cx="22"
        cy="22"
        r="18"
        fill="none"
        stroke="#393939"
        strokeWidth="3"
      />
      <circle
        cx="22"
        cy="22"
        r="18"
        fill="none"
        stroke={
          (pct ?? 0) >= 95
            ? "#f0524d"
            : (pct ?? 0) >= 80
              ? "#f5a623"
              : "#3ecf8e"
        }
        strokeWidth="3"
        pathLength="100"
        strokeDasharray={(pct ?? 0) + " 100"}
        transform="rotate(-90 22 22)"
        style={{ transition: "stroke-dasharray 500ms ease-out" }}
      />
      <text x="22" y="26" textAnchor="middle" fontSize="11" fill="#eee">
        {pct == null ? "?" : pct + "%"}
      </text>
    </svg>
  );
}
const fmt = (n: number) => n.toLocaleString();
function totals(rows: Sample[]) {
  const sum = (k: "requests" | "input" | "output" | "reported" | "success") =>
    rows.reduce((n, s) => n + (s[k] ?? 0), 0);
  return {
    requests: sum("requests"),
    ok: sum("success"),
    tokens: sum("reported")
      ? fmt(sum("input") + sum("output")) +
        (sum("reported") < sum("requests") ? "*" : "")
      : "Unknown",
  };
}
export function Usage({
  routes,
  refresh,
  providers: manage,
}: Screen & { providers: () => void }) {
  const [data, update] = useState<Sample[]>([]),
    [busy, wait] = useState(false),
    [error, fail] = useState("");
  const [now, tick] = useState(Date.now);
  useEffect(() => {
    let live = true;
    const load = () =>
      api
        .usage()
        .then((v) => {
          if (live) update(v);
        })
        .catch((e) => fail(String(e)));
    void load();
    const timer = setInterval(() => {
      tick(Date.now());
      void load();
    }, 15000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);
  async function reload() {
    wait(true);
    fail("");
    try {
      if (routes.some((r) => r.provider === "codex" && r.enabled && r.ready))
        await api.credential("codex", "test");
    } catch (e) {
      fail(String(e));
    } finally {
      await refresh();
      update(await api.usage());
      wait(false);
    }
  }
  const days = Array.from({ length: 30 }, (_, i) => {
    const day = Math.floor(now / 86400000) - 29 + i;
    return { day, count: totals(data.filter((s) => s.day === day)).requests };
  });
  const max = Math.max(1, ...days.map((d) => d.count));
  return (
    <div className="page scroll">
      <div>
        <div className="between">
          <h1>Usage</h1>
          <div className="row">
            <button onClick={manage}>Providers</button>
            <button className="outlined" disabled={busy} onClick={reload}>
              <RefreshCw className={busy ? "animate-spin" : ""} />
              Refresh
            </button>
          </div>
        </div>
        <p>
          Last 30 days · UTC · Requests include retries and failed attempts.
        </p>
        {error && <div className="danger">{error}</div>}
        <div className="stats">
          {routes.map((r) => {
            const s = totals(data.filter((v) => v.provider === r.provider));
            const codex = r.provider === "codex";
            const mins = r.resets ? Math.ceil((r.resets - now) / 60000) : 0;
            return (
              <section className="pCard" key={r.provider}>
                <div className="row">
                  <Mark p={r.provider} />
                  <strong>{providers[r.provider]}</strong>
                </div>
                {codex ? (
                  <div className="row mt-3">
                    <Ring route={r} />
                    <small>
                      {percent(r) == null
                        ? "Usage unknown"
                        : mins > 0
                          ? "Resets in " +
                            Math.floor(mins / 60) +
                            "h " +
                            (mins % 60) +
                            "m"
                          : "Reset unknown"}
                      <br />
                      {r.secondary != null &&
                      (!r.secondary_reset || r.secondary_reset > now)
                        ? "Secondary " + r.secondary + "%"
                        : ""}
                    </small>
                  </div>
                ) : (
                  <>
                    <h1>
                      {fmt(s.requests)} <small>requests</small>
                    </h1>
                    <small>Tokens · {s.tokens}</small>
                  </>
                )}
                {r.cooldown > now && (
                  <p>Next check {new Date(r.cooldown).toLocaleTimeString()}</p>
                )}
              </section>
            );
          })}
        </div>
        <section className="pCard">
          <div className="between">
            <h2>Requests</h2>
            <strong>{fmt(totals(data).requests)} total</strong>
          </div>
          <div className="bars">
            {days.map((d) => (
              <div
                key={d.day}
                title={
                  new Date(d.day * 86400000).toISOString().slice(0, 10) +
                  " · " +
                  d.count
                }
                style={{
                  height: d.count ? (100 * d.count) / max + "%" : "2px",
                  background: d.count ? "#9d8bf7" : "#444",
                }}
              />
            ))}
          </div>
          <div className="between">
            <small>30 days</small>
            <small>Today</small>
          </div>
        </section>
        <section className="pCard">
          <h2>By agent and model</h2>
          <table>
            <thead>
              <tr>
                <th>Agent</th>
                <th>Model</th>
                <th>Requests</th>
                <th>Completed</th>
                <th>Tokens</th>
              </tr>
            </thead>
            <tbody>
              {[
                ...new Map(
                  data.map((s) => [JSON.stringify([s.model, s.agent]), s]),
                ).values(),
              ].map(({ model: m, agent }) => {
                const s = totals(
                  data.filter((v) => v.model === m && v.agent === agent),
                );
                return (
                  <tr key={JSON.stringify([m, agent])}>
                    <td>{agent ?? "Nova"}</td>
                    <td>{label(m)}</td>
                    <td>{s.requests}</td>
                    <td>{s.ok}</td>
                    <td>{s.tokens}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          {!data.length && (
            <p>No requests yet. Your first conversation will appear here.</p>
          )}
        </section>
        <small>
          * Partial counts include only tokens reported by the provider. Usage
          is never estimated.
        </small>
      </div>
    </div>
  );
}

import { useEffect, useState } from "react";
import {
  Download,
  KeyRound,
  Plus,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import {
  date,
  media,
  providers,
  type Config,
  type Log,
  type Note,
  type Provider,
  type Settings,
} from "./api";
import type { Team } from "../team/team";
import "./media.css";

export type Page =
  "Skills" | "Memory" | "Logs" | "Export" | "Theme" | "Settings";
const panels: Page[] = [
  "Skills",
  "Memory",
  "Logs",
  "Export",
  "Theme",
  "Settings",
];
const themes = [
  ["graphite", "Graphite", "#191919"],
  ["midnight", "Midnight", "#181a2b"],
  ["contrast", "High contrast", "#070707"],
];
const base: Settings = {
  cloudflare_account: "",
  cloudflare_free: false,
  checkpoint: "",
  theme: "graphite",
};
export const applyTheme = (theme: string) =>
  (document.documentElement.dataset.theme = theme || "graphite");

function ImageSettings({
  current,
  save,
  refresh,
  act,
}: {
  current: Config;
  save: (config: Settings) => Promise<unknown>;
  refresh: () => Promise<void>;
  act: (work: () => Promise<unknown>) => void;
}) {
  const [cfg, set] = useState(current.config),
    [keys, key] = useState({ cloudflare: "", gemini: "", openai: "" }),
    [checkpoints, list] = useState<string[]>([]);
  const put = (p: Exclude<Provider, "comfy">) =>
    act(async () => {
      const value = keys[p].trim();
      key({ ...keys, [p]: "" });
      await media({ kind: "credential", provider: p, key: value });
      await refresh();
    });
  return (
    <>
      <form
        className="mediaPanel"
        onSubmit={(e) => {
          e.preventDefault();
          act(() => save(cfg));
        }}
      >
        <h2>Image providers</h2>
        <p>
          Cloudflare is selected by default. Enter your own account details.
          Tokens are stored in Windows Credential Manager.
        </p>
        <label>
          Cloudflare account ID
          <input
            value={cfg.cloudflare_account}
            onChange={(e) =>
              set({ ...cfg, cloudflare_account: e.target.value.trim() })
            }
            maxLength={32}
            placeholder="32-character account ID"
          />
        </label>
        <label className="mediaCheck">
          <input
            type="checkbox"
            checked={cfg.cloudflare_free}
            onChange={(e) => set({ ...cfg, cloudflare_free: e.target.checked })}
          />
          I verified this account uses Workers Free, with no paid overage.
        </label>
        <p>
          If unchecked, FreeBot asks you to approve each Cloudflare image as
          potentially paid. Check your Cloudflare dashboard again if your plan
          changes.
        </p>
        <div className="between">
          <h3>Local ComfyUI</h3>
          <button
            type="button"
            className="outlined"
            onClick={() =>
              act(async () =>
                list(await media<string[]>({ kind: "checkpoints" })),
              )
            }
          >
            <RefreshCw />
            Find checkpoints
          </button>
        </div>
        <p>
          Start ComfyUI on 127.0.0.1:8188. Choose a trusted local Stable
          Diffusion checkpoint. FreeBot sends a built-in local graph with no
          custom nodes.
        </p>
        <label>
          Checkpoint
          <select
            value={cfg.checkpoint}
            onChange={(e) => set({ ...cfg, checkpoint: e.target.value })}
          >
            <option value="">Choose checkpoint</option>
            {[...new Set([cfg.checkpoint, ...checkpoints].filter(Boolean))].map(
              (checkpoint) => (
                <option key={checkpoint}>{checkpoint}</option>
              ),
            )}
          </select>
        </label>
        <button className="primary">
          <Save />
          Save settings
        </button>
      </form>
      <section className="mediaPanel">
        <h2>Credentials</h2>
        <p>
          Gemini and OpenAI image requests ask before every generation. FreeBot
          uses no published or shared keys.
        </p>
        {(["cloudflare", "gemini", "openai"] as const).map((p) => (
          <form
            key={p}
            className="mediaCredential"
            onSubmit={(e) => {
              e.preventDefault();
              put(p);
            }}
          >
            <label>
              {providers[p]}
              <input
                type="password"
                autoComplete="off"
                spellCheck={false}
                maxLength={256}
                placeholder={
                  current.credentials[p]
                    ? "Stored in Windows Credential Manager"
                    : "Enter your own token"
                }
                value={keys[p]}
                onChange={(e) => key({ ...keys, [p]: e.target.value })}
              />
            </label>
            <div className="row">
              <button
                className="outlined"
                disabled={keys[p].trim().length < 16}
              >
                <KeyRound />
                Save
              </button>
              <button
                className="outlined"
                type="button"
                disabled={!current.credentials[p]}
                onClick={() =>
                  act(async () => {
                    await media({ kind: "forget_credential", provider: p });
                    await refresh();
                  })
                }
              >
                Disconnect
              </button>
            </div>
          </form>
        ))}
      </section>
    </>
  );
}
function Notes({
  page,
  team,
  items,
  act,
  refresh,
}: {
  page: "Skills" | "Memory";
  team: Team;
  items: Note[];
  act: (w: () => Promise<unknown>) => void;
  refresh: () => Promise<void>;
}) {
  const type = page === "Skills" ? "skill" : "memory";
  const [edit, set] = useState<Note>();
  return (
    <section className="mediaPanel">
      <div className="between">
        <h2>{page === "Skills" ? "Reusable instructions" : "Saved context"}</h2>
        <button
          className="primary"
          onClick={() =>
            set({
              id: null,
              agent: team.agents[0].id,
              kind: type,
              name: "",
              text: "",
              private: false,
              enabled: true,
            })
          }
        >
          <Plus />
          New entry
        </button>
      </div>
      <p>
        Enabled entries inform the selected agent in chat. Private entries apply
        only to Private chats. Public entries can reach the chat provider.
        Skills are text instructions.
      </p>
      {edit?.kind === type ? (
        <form
          className="noteEditor"
          onSubmit={(e) => {
            e.preventDefault();
            act(async () => {
              await media({ kind: "save_note", note: edit });
              set(undefined);
              await refresh();
            });
          }}
        >
          <label>
            Agent
            <select
              value={edit.agent}
              onChange={(e) => set({ ...edit, agent: Number(e.target.value) })}
            >
              {team.agents.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            Name
            <input
              required
              value={edit.name}
              maxLength={80}
              onChange={(e) => set({ ...edit, name: e.target.value })}
            />
          </label>
          <label>
            {type === "skill" ? "Instructions" : "Context"}
            <textarea
              required
              rows={5}
              value={edit.text}
              maxLength={2400}
              onChange={(e) => set({ ...edit, text: e.target.value })}
            />
          </label>
          <div className="row">
            <label className="mediaCheck">
              <input
                type="checkbox"
                checked={edit.enabled}
                onChange={(e) => set({ ...edit, enabled: e.target.checked })}
              />
              Enabled
            </label>
            <label className="mediaCheck">
              <input
                type="checkbox"
                checked={edit.private}
                disabled={!!items.find((n) => n.id === edit.id)?.private}
                onChange={(e) => set({ ...edit, private: e.target.checked })}
              />
              Private
            </label>
          </div>
          <div className="row">
            <button className="primary">
              <Save />
              Save entry
            </button>
            <button
              type="button"
              className="outlined"
              onClick={() => set(undefined)}
            >
              Cancel
            </button>
          </div>
        </form>
      ) : null}
      {items
        .filter((n) => n.kind === type)
        .map((n) => (
          <article key={n.id} className="mediaNote between">
            <div>
              <strong>{n.name}</strong>
              <p>
                {team.agents.find((a) => a.id === n.agent)?.name} ·{" "}
                {n.private ? "Private" : "Public"} ·{" "}
                {n.enabled ? "Enabled" : "Disabled"}
              </p>
            </div>
            <div className="row">
              <button className="outlined" onClick={() => set(n)}>
                Edit
              </button>
              <button
                aria-label={"Remove " + n.name}
                className="danger"
                onClick={() =>
                  act(async () => {
                    await media({ kind: "remove_note", id: n.id });
                    await refresh();
                  })
                }
              >
                <Trash2 />
              </button>
            </div>
          </article>
        ))}
    </section>
  );
}

export function MorePage({
  page,
  choose,
  team,
  open,
}: {
  page: Page;
  choose: (p: Page) => void;
  team: Team;
  open: (id: number) => void;
}) {
  const [config, set] = useState<Config>(),
    [notes, setNotes] = useState<Note[]>([]),
    [logs, setLogs] = useState<Log[]>([]),
    [error, fail] = useState(""),
    [busy, wait] = useState(false),
    [privateExport, include] = useState(false),
    [result, finish] = useState("");
  const refresh = async () => set(await media<Config>({ kind: "settings" }));
  const noteRefresh = async () =>
    setNotes(await media<Note[]>({ kind: "notes" }));
  const logsRefresh = async () => setLogs(await media<Log[]>({ kind: "logs" }));
  useEffect(() => {
    let alive = true;
    const load =
      page === "Skills" || page === "Memory"
        ? noteRefresh
        : page === "Logs"
          ? logsRefresh
          : refresh;
    void load().catch((e) => {
      if (alive) fail(String(e));
    });
    return () => {
      alive = false;
    };
  }, [page]);
  function act(work: () => Promise<unknown>) {
    if (busy) return;
    wait(true);
    fail("");
    finish("");
    void work()
      .catch((e) => fail(String(e)))
      .finally(() => wait(false));
  }
  async function save(s: Settings) {
    await media({ kind: "save_settings", settings: s });
    applyTheme(s.theme);
    await refresh();
    finish("Saved locally.");
  }
  return (
    <section className="mediaPage morePage">
      <header className="mediaPageHead">
        <div className="mediaEyebrow">More</div>
        <h1>{page}</h1>
      </header>
      <nav className="mediaFilters" aria-label="More settings">
        {panels.map((p) => (
          <button
            key={p}
            aria-pressed={p === page}
            onClick={() => {
              fail("");
              finish("");
              choose(p);
            }}
          >
            {p}
          </button>
        ))}
      </nav>
      {error && (
        <p className="mediaError between" role="alert">
          {error}
          <button aria-label="Dismiss error" onClick={() => fail("")}>
            <X />
          </button>
        </p>
      )}
      {result && (
        <p role="status" className="mediaSuccess">
          {result}
        </p>
      )}
      <fieldset disabled={busy}>
        {page === "Settings" ? (
          config ? (
            <ImageSettings
              current={config}
              act={act}
              refresh={refresh}
              save={save}
            />
          ) : (
            <p>Loading settings…</p>
          )
        ) : page === "Skills" || page === "Memory" ? (
          <Notes
            key={page}
            page={page}
            team={team}
            items={notes}
            act={act}
            refresh={noteRefresh}
          />
        ) : page === "Logs" ? (
          <section className="mediaPanel">
            <div className="between">
              <h2>Recent run activity</h2>
              <button className="outlined" onClick={() => act(logsRefresh)}>
                <RefreshCw />
                Refresh
              </button>
            </div>
            <p>
              Run types, timestamps, and statuses. Prompts and credentials are
              excluded.
            </p>
            {logs.length ? (
              <table className="mediaLogs">
                <thead>
                  <tr>
                    <th>Type</th>
                    <th>Time</th>
                    <th>Status</th>
                    <th>Source</th>
                  </tr>
                </thead>
                <tbody>
                  {logs.map((x, i) => (
                    <tr key={i}>
                      <td>{x.kind}</td>
                      <td>{date(x.created)}</td>
                      <td>{x.status}</td>
                      <td>
                        {x.thread && (
                          <button onClick={() => open(x.thread!)}>
                            Open thread
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p>No runs yet.</p>
            )}
          </section>
        ) : page === "Theme" ? (
          <section className="mediaPanel">
            <h2>Appearance</h2>
            <div className="mediaThemes">
              {themes.map(([id, label, color]) => (
                <button
                  key={id}
                  className="outlined"
                  style={{ background: color }}
                  aria-pressed={(config?.config.theme || "graphite") === id}
                  disabled={!config}
                  onClick={() =>
                    act(() => save({ ...base, ...config?.config, theme: id }))
                  }
                >
                  {label}
                </button>
              ))}
            </div>
          </section>
        ) : (
          <section className="mediaPanel">
            <h2>Export your data</h2>
            <p>
              Save an unencrypted JSON copy of chats, agent profiles, notes and
              Library items. Provider credentials, connection settings, and
              operating logs are excluded. Private content is optional.
            </p>
            <label className="mediaCheck">
              <input
                type="checkbox"
                checked={privateExport}
                onChange={(e) => include(e.target.checked)}
              />
              Include private chats, local workflows, and private Library items
            </label>
            <button
              className="primary"
              onClick={() =>
                act(async () => {
                  if (
                    await media<boolean | null>({
                      kind: "export",
                      include_private: privateExport,
                    })
                  )
                    finish("Export saved.");
                })
              }
            >
              <Download />
              Choose export location
            </button>
            <p className="mediaSuccess">
              <ShieldCheck />
              Credentials stay in Windows Credential Manager.
            </p>
          </section>
        )}
      </fieldset>
      {busy && <p role="status">Working…</p>}
    </section>
  );
}

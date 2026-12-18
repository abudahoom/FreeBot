import { useState, type ComponentProps } from "react";
import {
  ArrowLeft,
  ArrowUpRight,
  ChevronRight,
  FilePenLine,
  FileSearch,
  FolderOpen,
  History,
  MessageSquarePlus,
  Network,
  Plus,
  RefreshCw,
  Settings2,
  Trash2,
  Undo2,
  Users,
  Workflow,
  X,
  Check,
  ShieldCheck,
  Wrench,
} from "lucide-react";
import { Avatar } from "../../avatar/Avatar";
import {
  type Team,
  type Profile,
  type Server,
  type Task,
  manage,
  nova,
  person,
} from "./team";
import models from "../../models.json";
import "./team.css";
const hues = ["#8b7cf6", "#45ceae", "#ffb854", "#ff86b6", "#68b5ff", "#e06d5e"];
export function Face({
  agent,
  ...props
}: ComponentProps<typeof Avatar> & { agent: Profile }) {
  const rotate = [0, -105, 144, 66, -42, 107][
    Math.max(0, hues.indexOf(agent.color))
  ];
  return (
    <span
      className="teamFace"
      style={{ filter: rotate ? "hue-rotate(" + rotate + "deg)" : undefined }}
    >
      <Avatar {...props} />
    </span>
  );
}
export type Tab = "Agents" | "MCP servers" | "Activity";
type Act = (
  action: Record<string, unknown>,
  onDone?: (v: unknown) => void,
) => Promise<void>;
function AgentEditor({ profile, act }: { profile: Profile; act: Act }) {
  const [a, edit] = useState(profile);
  return (
    <form
      className="teamCard editor"
      onSubmit={(e) => {
        e.preventDefault();
        void act({ kind: "save", profile: a });
      }}
    >
      <header className="row">
        <Face agent={a} size={62} mood="idle" />
        <div>
          <h2>{a.name || "New agent"}</h2>
          <div className="row shades">
            {hues.map((color, i) => (
              <button
                type="button"
                key={color}
                aria-label={"Color " + (i + 1)}
                aria-pressed={a.color === color}
                style={{ background: color }}
                onClick={() => edit({ ...a, color })}
              >
                {a.color === color && <Check />}
              </button>
            ))}
          </div>
        </div>
      </header>
      <label>
        Name
        <input
          maxLength={32}
          required
          value={a.name}
          onChange={(e) => edit({ ...a, name: e.target.value })}
        />
      </label>
      <label>
        Instructions
        <textarea
          rows={4}
          placeholder="Describe this agent’s role and how it should respond…"
          maxLength={4000}
          value={a.prompt}
          onChange={(e) => edit({ ...a, prompt: e.target.value })}
        />
      </label>
      <label>
        Model for new chats and handoffs
        <select
          value={a.model || ""}
          onChange={(e) => edit({ ...a, model: e.target.value || null })}
        >
          <option value="">Automatic</option>
          {models.map((m) => (
            <option key={m.id} value={m.id}>
              {m.name} · {m.provider}
            </option>
          ))}
        </select>
      </label>
      <p>Keep credentials out of instructions. Choose a folder after saving.</p>
      <button className="primary" type="submit">
        Save agent
      </button>
    </form>
  );
}
const fresh = {
  name: "",
  transport: "https",
  endpoint: "",
  args: "[]",
  token: "",
};
function ServerEditor({ act }: { act: Act }) {
  const [s, set] = useState(fresh),
    [error, fail] = useState("");
  return (
    <form
      className="teamCard editor"
      onSubmit={(e) => {
        e.preventDefault();
        let args;
        try {
          args = JSON.parse(s.args);
          if (!Array.isArray(args) || args.some((t) => typeof t !== "string"))
            throw Error();
        } catch {
          fail("Use a JSON list of arguments.");
          return;
        }
        const { name, endpoint, transport, token } = s;
        set({ ...s, token: "" });
        fail("");
        void act({
          kind: "add",
          server: { name, endpoint, transport, args },
          token,
        });
      }}
    >
      <div className="between">
        <h2>Add MCP server</h2>
        <button
          type="button"
          className="outlined"
          onClick={() =>
            set({
              ...fresh,
              name: "Blender",
              transport: "stdio",
              args: '["blender-mcp"]',
            })
          }
        >
          Blender preset
        </button>
      </div>
      <label>
        Server name
        <input
          value={s.name}
          required
          placeholder="Design tools"
          onChange={(e) => set({ ...s, name: e.target.value })}
        />
      </label>
      <label>
        Transport
        <select
          value={s.transport}
          onChange={(e) =>
            set({ ...fresh, name: s.name, transport: e.target.value })
          }
        >
          <option value="https">Streamable HTTP over HTTPS</option>
          <option value="stdio">Local executable · stdio</option>
        </select>
      </label>
      {s.transport === "stdio" ? (
        <>
          <button
            type="button"
            className="outlined"
            onClick={() =>
              act({ kind: "executable" }, (v) => {
                if (typeof v === "string") set({ ...s, endpoint: v });
              })
            }
          >
            <FolderOpen /> Choose trusted executable
          </button>
          <code>
            {s.endpoint ||
              (s.name === "Blender"
                ? "Choose an installed uvx.exe, or choose a Blender MCP executable and use [] below."
                : "Only a trusted local .exe")}
          </code>
          <label>
            Arguments as a JSON list
            <input
              value={s.args}
              onChange={(e) => set({ ...s, args: e.target.value })}
            />
          </label>
          <p className="warn">
            Connecting runs this program as you. It can access your files and
            may install packages. FreeBot cannot sandbox it. Keep secrets out of
            arguments.
          </p>
        </>
      ) : (
        <>
          <label>
            Server URL
            <input
              type="url"
              placeholder="https://example.com/mcp"
              value={s.endpoint}
              required
              onChange={(e) => set({ ...s, endpoint: e.target.value })}
            />
          </label>
          <label>
            Bearer token · optional
            <input
              type="password"
              autoComplete="off"
              placeholder="Stored in Windows Credential Manager"
              value={s.token}
              onChange={(e) => set({ ...s, token: e.target.value })}
            />
          </label>
        </>
      )}
      {error && <p className="warn">{error}</p>}
      <label className="agree">
        <input type="checkbox" required />I trust this server. Connect and
        inspect its tools.
      </label>
      <button className="primary" disabled={!s.endpoint}>
        Connect server
      </button>
    </form>
  );
}
function ServerCard({
  team,
  server: s,
  act,
}: {
  team: Team;
  server: Server;
  act: Act;
}) {
  const [agent, choose] = useState(team.agents[0].id),
    [remove, ask] = useState(false);
  return (
    <section className="teamCard">
      <div className="row">
        <Network />
        <h2>{s.name}</h2>
        <span className="teamTag">{s.transport.toUpperCase()}</span>
        <button
          className="ml-auto"
          title="Reconnect and check tool definitions"
          onClick={() => act({ kind: "refresh", server: s.id })}
        >
          <RefreshCw />
          Reconnect
        </button>
        <button aria-label="Remove server" onClick={() => ask(!remove)}>
          <Trash2 />
        </button>
      </div>
      <p>{s.endpoint}</p>
      {remove && (
        <div className="row">
          Remove all access and the stored token?{" "}
          <button onClick={() => ask(false)}>Cancel</button>
          <button
            className="danger"
            onClick={() => act({ kind: "remove", server: s.id })}
          >
            Remove
          </button>
        </div>
      )}
      <div className="between toolRow">
        <span>{s.tools.length} tools · checked on connection</span>
        <select
          aria-label="Manage access for"
          value={agent}
          onChange={(e) => choose(+e.target.value)}
        >
          {team.agents.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
      </div>
      {s.tools.map((tool) => {
        const allow = s.grants.some(([a, n]) => a === agent && tool.name === n);
        return (
          <div className="row toolRow" key={tool.name}>
            <details className="flex-1">
              <summary>{tool.name}</summary>
              <p>{tool.description}</p>
              <pre>{JSON.stringify(tool.inputSchema, null, 2)}</pre>
            </details>
            <button
              role="switch"
              aria-checked={allow}
              aria-label={
                "Allow " + tool.name + " for " + person(team, agent).name
              }
              className="toggle"
              onClick={() =>
                act({
                  kind: "grant",
                  server: s.id,
                  tool: tool.name,
                  agent,
                  allow: !allow,
                })
              }
            >
              <i />
            </button>
          </div>
        );
      })}
    </section>
  );
}
export function TeamPage({
  team,
  tab,
  change,
  refresh,
  back,
  start,
}: {
  team: Team;
  tab: Tab;
  change: (s: Tab) => void;
  refresh: () => Promise<void>;
  back: () => void;
  start: (id: number) => void;
}) {
  const [edit, set] = useState<Profile>(),
    [add, adding] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState(""),
    [confirm, ask] = useState(0);
  const act: Act = async (action, done) => {
    if (busy) return;
    wait(true);
    fail("");
    try {
      const result = await manage(action);
      if (done) done(result);
      else {
        await refresh();
        set(undefined);
        adding(false);
        ask(0);
      }
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  };
  const select = (v: Tab) => {
    if (!busy) {
      set(undefined);
      adding(false);
      fail("");
      change(v);
      void refresh().catch((e) => fail(String(e)));
    }
  };
  return (
    <div className="teamPage">
      <aside>
        <button onClick={back}>
          <ArrowLeft />
          Threads
        </button>
        <h2>Workspace</h2>
        {(["Agents", "MCP servers", "Activity"] as Tab[]).map((v, i) => {
          const Icon = [Users, Network, History][i];
          return (
            <button key={v} aria-pressed={tab === v} onClick={() => select(v)}>
              <Icon />
              {v}
            </button>
          );
        })}
      </aside>
      <div className="flex-1 scroll">
        <div className="teamBody">
          <header className="between">
            <h1>{tab}</h1>
            {edit || add ? (
              <button onClick={() => select(tab)}>
                <X />
                Cancel
              </button>
            ) : tab === "Activity" ? (
              <button onClick={() => select(tab)}>
                <RefreshCw />
                Refresh
              </button>
            ) : (
              <button
                className="primary"
                onClick={() =>
                  tab === "Agents"
                    ? set({ ...nova, id: 0, name: "" })
                    : adding(true)
                }
              >
                <Plus />
                {tab === "Agents" ? "New agent" : "Add server"}
              </button>
            )}
          </header>
          {busy && <p role="status">Working…</p>}
          {error && (
            <p className="warn" role="alert">
              {error}
            </p>
          )}
          <fieldset disabled={busy}>
            {tab === "Agents" ? (
              edit ? (
                <AgentEditor profile={edit} act={act} />
              ) : (
                <>
                  <p>
                    Give each agent a role and a project folder. Start a thread
                    here, or ask a teammate from any public chat.
                  </p>
                  {team.agents.map((a) => (
                    <section className="teamCard" key={a.id}>
                      <div className="row">
                        <Face agent={a} mood="idle" size={52} />
                        <div className="flex-1 min-w-0">
                          <h2>{a.name}</h2>
                          <p>
                            {models.find((m) => m.id === a.model)?.name ||
                              "Automatic"}
                          </p>
                        </div>
                        <button onClick={() => set(a)}>
                          <Settings2 />
                          Edit
                        </button>
                        <button
                          className="outlined"
                          onClick={() => start(a.id)}
                        >
                          <MessageSquarePlus />
                          New chat
                        </button>
                      </div>
                      <p>{a.prompt || "General assistant"}</p>
                      <div className="toolRow row">
                        <FolderOpen />
                        <span
                          className="truncate flex-1"
                          title={a.workspace || ""}
                        >
                          {a.workspace || "No folder selected"}
                        </span>
                        <button
                          onClick={() =>
                            act({ kind: "folder", agent: a.id, clear: false })
                          }
                        >
                          {a.workspace ? "Change" : "Choose folder"}
                        </button>
                        {a.workspace && (
                          <button
                            aria-label={"Disconnect " + a.name + " folder"}
                            onClick={() =>
                              act({ kind: "folder", agent: a.id, clear: true })
                            }
                          >
                            <X />
                          </button>
                        )}
                      </div>
                    </section>
                  ))}
                </>
              )
            ) : tab === "MCP servers" ? (
              add ? (
                <ServerEditor act={act} />
              ) : (
                <>
                  <p>
                    Grant access one tool at a time. Every call needs your
                    confirmation. Reconnect to review changed tools.
                  </p>
                  {!team.servers.length && (
                    <div className="teamEmpty">
                      <Network />
                      <h2>No servers connected</h2>
                      <p>
                        Use the Blender preset or add a trusted local or HTTPS
                        server.
                      </p>
                      <button className="outlined" onClick={() => adding(true)}>
                        Set up MCP
                        <ArrowUpRight />
                      </button>
                    </div>
                  )}
                  {team.servers.map((s) => (
                    <ServerCard key={s.id} server={s} team={team} act={act} />
                  ))}
                </>
              )
            ) : (
              <>
                <p>
                  Recent actions on this PC. Check an unknown result before
                  allowing another attempt.
                </p>
                {!team.calls.length && (
                  <div className="teamEmpty">
                    <ShieldCheck />
                    <h2>No actions yet</h2>
                    <p>File approvals and MCP calls will appear here.</p>
                  </div>
                )}
                {team.calls.map((c) => (
                  <section className="teamCard" key={c.id}>
                    <div className="row">
                      <Face
                        agent={person(team, c.agent)}
                        size={30}
                        mood="idle"
                        still
                      />
                      <strong>{person(team, c.agent).name}</strong>
                      <span className="teamTag">{c.status}</span>
                      <small className="ml-auto">
                        {new Date(c.started).toLocaleString()}
                      </small>
                    </div>
                    <code>{c.target}</code>
                    {c.status === "unknown" && (
                      <>
                        <p>
                          FreeBot stopped before it could confirm the result.
                          Retry only unlocks the thread. You must submit again.
                        </p>
                        <div className="row">
                          {["completed", "retry", "abort"].map((v) => (
                            <button
                              className="outlined"
                              key={v}
                              onClick={() =>
                                act({ kind: "review", call: c.id, decision: v })
                              }
                            >
                              {v === "completed"
                                ? "Mark done"
                                : v === "retry"
                                  ? "Allow retry"
                                  : "Abort"}
                            </button>
                          ))}
                        </div>
                      </>
                    )}
                    {c.undo &&
                      c.status === "done" &&
                      (confirm === c.id ? (
                        <div className="row">
                          Restore the previous version or delete the new file?
                          <button onClick={() => ask(0)}>Cancel</button>
                          <button
                            className="danger"
                            onClick={() =>
                              act({
                                kind: "review",
                                call: c.id,
                                decision: "undo",
                              })
                            }
                          >
                            Confirm undo
                          </button>
                        </div>
                      ) : (
                        <button onClick={() => ask(c.id)}>
                          <Undo2 />
                          Undo
                        </button>
                      ))}
                  </section>
                ))}
              </>
            )}
          </fieldset>
        </div>
      </div>
    </div>
  );
}
export function ToolMenu({
  team,
  agent,
  choose,
  settings,
  close,
}: {
  team: Team;
  agent: Profile;
  choose: (v: Task) => void;
  settings: (v: Tab) => void;
  close: () => void;
}) {
  const [mode, set] = useState(""),
    [path, file] = useState(""),
    [args, write] = useState(""),
    [error, fail] = useState("");
  const tools = team.servers.flatMap((s) =>
    s.tools
      .filter((t) =>
        s.grants.some(([id, n]) => id === agent.id && n === t.name),
      )
      .map((t) => ({
        server: s.id,
        title: s.name,
        tool: t.name,
        schema: t.inputSchema,
      })),
  );
  const selected = tools.find((v) => v.server + "/" + v.tool === mode);
  return (
    <div
      className="scrim taskScrim"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <section
        className="taskMenu popup"
        role="dialog"
        aria-label="Choose a task"
      >
        <header className="between">
          <h2>{agent.name} · Tools</h2>
          <button onClick={close} aria-label="Close tools">
            <X />
          </button>
        </header>
        {selected ? (
          <>
            <h3>
              {selected.title} · {selected.tool}
            </h3>
            <details>
              <summary>Input schema</summary>
              <pre>{JSON.stringify(selected.schema, null, 2)}</pre>
            </details>
            <label>
              JSON arguments · optional
              <textarea
                rows={4}
                value={args}
                placeholder="Leave blank for the agent to propose arguments."
                onChange={(e) => write(e.target.value)}
              />
            </label>
            <p>Review the exact arguments before the tool runs.</p>
            {error && <p className="warn">{error}</p>}
            <button
              className="primary"
              onClick={() => {
                try {
                  const v = args.trim() ? JSON.parse(args) : null;
                  if (
                    args.trim() &&
                    (!v || Array.isArray(v) || typeof v !== "object")
                  )
                    throw Error();
                  choose({
                    kind: "mcp",
                    server: selected.server,
                    tool: selected.tool,
                    args: v,
                  });
                } catch {
                  fail("Enter a JSON object.");
                }
              }}
            >
              Use tool
            </button>
          </>
        ) : mode === "read" || mode === "write" ? (
          <>
            <h3>
              {mode === "read" ? "Read a project file" : "Save the next reply"}
            </h3>
            {agent.workspace ? (
              <>
                <code>{agent.workspace}</code>
                <label>
                  Relative path
                  <input
                    value={path}
                    placeholder={mode === "read" ? "README.md" : "notes.md"}
                    onChange={(e) => file(e.target.value)}
                  />
                </label>
                <p>
                  {mode === "read"
                    ? "Review before sending file text to the model."
                    : "Save as .txt or .md. You’ll review the full text before saving."}
                </p>
                <button
                  className="primary"
                  disabled={!path.trim()}
                  onClick={() => choose({ kind: mode, path })}
                >
                  Attach action
                </button>
              </>
            ) : (
              <button className="outlined" onClick={() => settings("Agents")}>
                <FolderOpen /> Choose a project folder
              </button>
            )}
          </>
        ) : (
          <>
            <p>Ask a teammate · includes conversation history</p>
            <div className="row flex-wrap">
              {team.agents
                .filter((a) => a.id !== agent.id)
                .map((a) => (
                  <button
                    key={a.id}
                    className="outlined"
                    onClick={() => choose({ kind: "handoff", agent: a.id })}
                  >
                    <Face agent={a} mood="idle" size={25} still />
                    {a.name}
                  </button>
                ))}
            </div>
            <p>Project files</p>
            <button className="taskLine" onClick={() => set("read")}>
              <FileSearch />
              Read and discuss
              <ChevronRight />
            </button>
            <button className="taskLine" onClick={() => set("write")}>
              <FilePenLine />
              Write a document
              <ChevronRight />
            </button>
            <p>MCP tools</p>
            {tools.map((v) => (
              <button
                className="taskLine"
                key={v.server + "/" + v.tool}
                onClick={() => set(v.server + "/" + v.tool)}
              >
                <Wrench />
                {v.title} · {v.tool}
                <ChevronRight />
              </button>
            ))}
            <button
              className="taskLine"
              onClick={() => settings("MCP servers")}
            >
              <Workflow />
              Manage tool access
              <ChevronRight />
            </button>
          </>
        )}
      </section>
    </div>
  );
}

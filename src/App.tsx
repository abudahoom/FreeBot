import { useEffect, useReducer, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { motion, useReducedMotion } from "framer-motion";
import {
  Orbit,
  Users,
  Network,
  History,
  MessagesSquare,
  LayoutDashboard,
  Workflow,
  CalendarDays,
  ChartColumn,
  LibraryBig,
  Plug,
  Ellipsis,
  Minus,
  Square,
  X,
  Search,
  Plus,
  SlidersHorizontal,
  Pin,
  Trash2,
  Pencil,
  LockKeyhole,
  PanelLeft,
  Keyboard,
  WifiOff,
  ChevronRight,
  Check,
} from "lucide-react";
import { Face, TeamPage, type Tab } from "./features/team/Studio";
import { person, empty, manage, loadTeam } from "./features/team/team";
import { api, matches, type Thread, type Change } from "./features/threads/api";
import { Session } from "./features/threads/session";
import { Library } from "./features/media/Library";
import { MorePage, applyTheme, type Page } from "./features/media/Settings";
import { media, type Config } from "./features/media/api";
import { Automation } from "./features/automation/Automation";
import { Chat } from "./features/threads/Chat";
import { Providers, Usage, Ring } from "./features/providers/Providers";
import type { Route } from "./features/threads/api";
import "./features/providers/routes.css";
import { Account, account } from "./Account";
const pages = [
  "Threads",
  "Dashboard",
  "Workflows",
  "Schedules",
  "Usage",
  "Library",
  "Providers",
  "More",
];
const icons = [
  MessagesSquare,
  LayoutDashboard,
  Workflow,
  CalendarDays,
  ChartColumn,
  LibraryBig,
  Plug,
  Ellipsis,
];
const stamp = (time: number) =>
  new Date(time).toDateString() === new Date().toDateString()
    ? new Date(time).toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
      })
    : new Date(time).toLocaleDateString([], { month: "short", day: "numeric" });
export function App() {
  const [signed, setSigned] = useState(false);
  const [sync, setSync] = useState("Saved chats");
  const signedIn = useRef(false);
  useEffect(() => {
    signedIn.current = signed;
    setSync("Saved chats");
  }, [signed]);
  async function saveChat(n: number) {
    if (!signedIn.current) return;
    setSync("Saving…");
    try {
      const result = await account<string>("save", { id: n });
      setSync(result === "saved" ? "Saved chats" : "Local only");
    } catch (e) {
      setSync("Sync failed");
      report(e);
    }
  }
  const [page, go] = useState(0),
    [more, menu] = useState(false),
    [help, keys] = useState(false);
  const [panel, setPanel] = useState<Page>("Settings");
  const [sidebar, side] = useState(true),
    [preview, show] = useState(false),
    [online, network] = useState(navigator.onLine);
  const [routes, setRoutes] = useState<Route[]>([]),
    [list, setList] = useState<Thread[]>(),
    [id, select] = useState<number>();
  const [q, query] = useState(""),
    [unread, filter] = useState(false),
    [pins, onlyPins] = useState(false);
  const [warning, alert] = useState(""),
    [target, options] = useState<Thread>(),
    [dialog, modal] = useState<"delete" | "rename">();
  const [, render] = useReducer((x) => x + 1, 0);
  const search = useRef<HTMLInputElement>(null);
  const sessions = useRef(new Map<number, Session>());
  const serial = useRef(0);
  const reduced = useReducedMotion();
  const current = list?.find((t) => t.id === id) ?? list?.[0];
  const saved = routes.some((r) => r.ready && r.enabled);
  const plan = routes.find((r) => r.provider === "codex" && r.enabled);
  const [team, setTeam] = useState(empty),
    [tab, setTab] = useState<Tab>("Agents");
  async function updateTeam() {
    setTeam((await loadTeam()) ?? empty);
  }
  function morePage(p: Page) {
    close();
    setPanel(p);
    go(8);
  }
  useEffect(() => {
    void media<Config>({ kind: "settings" })
      .then((v) => {
        if (v) applyTheme(v.config.theme);
      })
      .catch(() => {});
  }, []);
  function studio(tab: Tab) {
    close();
    go(7);
    setTab(tab);
    void updateTeam().catch(report);
  }
  async function refresh() {
    await updateTeam().catch(() => {});
    setRoutes(await api.routing());
  }
  function report(e: unknown) {
    alert(String(e));
  }
  async function reload() {
    const count = ++serial.current;
    const data = await api.threads();
    if (count === serial.current) setList(data);
  }
  function session(n: number) {
    if (!sessions.current.has(n))
      sessions.current.set(
        n,
        new Session(n, render, async () => {
          await reload();
          void saveChat(n);
          await refresh();
        }),
      );
    return sessions.current.get(n)!;
  }
  function close() {
    menu(false);
    keys(false);
    options(undefined);
    modal(undefined);
  }
  function navigate(n: number) {
    close();
    if (n === 7) {
      menu(!more);
      return;
    }
    go(n);
  }
  function open(n: number) {
    select(n);
    go(0);
    close();
  }
  async function create(agent?: number) {
    try {
      const n = agent
        ? await manage<number>({ kind: "start", agent })
        : signed
          ? await account<number>("new")
          : await api.create();
      await reload();
      filter(false);
      onlyPins(false);
      query("");
      open(n);
    } catch (e) {
      report(e);
    }
  }
  async function change(t: Thread, c: Change) {
    try {
      await api.change(t.id, c);
      if (typeof c === "object" && "rename" in c) void saveChat(t.id);
      close();
      if (c === "delete") {
        sessions.current.delete(t.id);
        if (list?.length === 1) return create();
      }
      await reload();
    } catch (e) {
      report(e);
    }
  }
  useEffect(() => {
    reload().catch(report);
    api.routing().then(setRoutes).catch(report);
    loadTeam()
      .then((data) => setTeam(data ?? empty))
      .catch(() => {});
    const connection = () => network(navigator.onLine);
    const resize = () => {
      if (innerWidth < 1200) show(false);
    };
    window.addEventListener("online", connection);
    window.addEventListener("offline", connection);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("online", connection);
      window.removeEventListener("offline", connection);
      window.removeEventListener("resize", resize);
    };
  }, []);
  useEffect(() => {
    if (page === 0 && current?.unread && document.hasFocus())
      api.change(current.id, "read").then(reload).catch(report);
    const read = () => {
      if (page === 0 && current?.unread)
        api.change(current.id, "read").then(reload).catch(report);
    };
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [current?.id, current?.unread, page]);
  useEffect(() => {
    function keyboard(e: KeyboardEvent) {
      if (e.key === "Escape") {
        close();
        query("");
        return;
      }
      if (!e.ctrlKey || dialog) return;
      if (e.key.toLowerCase() === "k" || e.code === "KeyK") {
        e.preventDefault();
        navigate(0);
        side(true);
        filter(false);
        onlyPins(false);
        requestAnimationFrame(() => {
          search.current?.focus();
          search.current?.select();
        });
      }
      const digit = /^(Digit|Numpad)[1-8]$/.test(e.code)
        ? e.code.slice(-1)
        : e.key;
      if (/^[1-8]$/.test(digit)) {
        e.preventDefault();
        navigate(+digit - 1);
      }
    }
    document.addEventListener("keydown", keyboard);
    return () => document.removeEventListener("keydown", keyboard);
  });
  const visible = list?.filter(
    (t) => (!pins || t.pinned) && (!unread || t.unread) && matches(t, q),
  );

  return (
    <div className="shell">
      <header className="title row" data-tauri-drag-region>
        <Orbit className="brand" />
        <strong>FreeBot</strong>
        {page === 0 && (
          <button title="Toggle sidebar" onClick={() => side(!sidebar)}>
            <PanelLeft />
          </button>
        )}
        <span className="flex-1" data-tauri-drag-region />
        <Account
          signed={signed}
          status={sync}
          onChange={setSigned}
          onOpen={async (n) => {
            await reload();
            query("");
            filter(false);
            onlyPins(false);
            open(n);
          }}
        />
        <button
          aria-label="Minimize"
          onClick={() => getCurrentWindow().minimize()}
        >
          <Minus />
        </button>
        <button
          aria-label="Maximize or restore"
          onClick={() => getCurrentWindow().toggleMaximize()}
        >
          <Square />
        </button>
        <button
          className="close"
          aria-label="Hide to tray"
          title="Hide to tray"
          onClick={() => getCurrentWindow().close()}
        >
          <X />
        </button>
      </header>
      {!online && (
        <div className="banner">
          <WifiOff />
          You’re offline. Select a local model to chat or keep your draft here.
        </div>
      )}
      {warning && (
        <div role="alert" className="banner">
          {warning}
          <button
            onClick={() => {
              alert("");
              if (!list) reload().catch(report);
            }}
          >
            {!list ? "Retry" : <X />}
          </button>
        </div>
      )}
      <div className="flex min-h-0 flex-1">
        <nav className="rail">
          {icons.map((I, i) => (
            <button
              key={i}
              aria-label={pages[i]}
              aria-pressed={
                i === 7 ? more || page === 7 || page === 8 : i === page
              }
              onClick={() => navigate(i)}
            >
              <I />
              <span>
                {pages[i]}
                <kbd>Ctrl+{i + 1}</kbd>
              </span>
            </button>
          ))}
          <div className="flex-1" />
          {plan && (
            <button aria-label="Codex usage" onClick={() => navigate(4)}>
              <Ring route={plan} compact />
            </button>
          )}
          <button aria-label="Keyboard shortcuts" onClick={() => keys(true)}>
            <Keyboard />
            <span>Keyboard shortcuts</span>
          </button>
        </nav>
        {more && (
          <>
            <div className="scrim clear" onClick={close} />
            <motion.div
              className="popup more"
              initial={{ opacity: 0, scale: 0.96 }}
              animate={{ opacity: 1, scale: 1 }}
              transition={{ type: "spring", stiffness: 400, damping: 30 }}
            >
              <button
                onClick={() => {
                  menu(false);
                  keys(true);
                }}
              >
                <Keyboard />
                Keyboard shortcuts
              </button>
              <button onClick={() => navigate(6)}>
                <Plug />
                Provider settings
              </button>
              <button onClick={() => studio("Agents")}>
                <Users />
                Agents
              </button>
              <button onClick={() => studio("MCP servers")}>
                <Network />
                MCP servers
              </button>
              <button onClick={() => studio("Activity")}>
                <History />
                Activity
              </button>
              {(
                [
                  "Skills",
                  "Memory",
                  "Logs",
                  "Export",
                  "Theme",
                  "Settings",
                ] as const
              ).map((p) => (
                <button key={p} onClick={() => morePage(p)}>
                  {p}
                </button>
              ))}
              <small>FreeBot · 0.5.0</small>
            </motion.div>
          </>
        )}
        <motion.main
          key={page}
          className="flex flex-1 min-w-0"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ duration: reduced ? 0.1 : 0.14 }}
        >
          {page === 0 ? (
            <>
              {sidebar && (
                <section className="sidebar">
                  <div className="row">
                    <label className="search">
                      <Search />
                      <input
                        aria-label="Search threads"
                        ref={search}
                        placeholder="Search"
                        value={q}
                        onChange={(e) => query(e.target.value)}
                      />
                      {q ? (
                        <button
                          aria-label="Clear search"
                          onClick={() => query("")}
                        >
                          <X />
                        </button>
                      ) : (
                        <kbd>Ctrl K</kbd>
                      )}
                    </label>
                    <button
                      className="new"
                      title="New thread"
                      aria-label="New thread"
                      onClick={() => create()}
                    >
                      <Plus />
                    </button>
                  </div>
                  <button
                    className="teamShortcut"
                    onClick={() => studio("Agents")}
                  >
                    <Users />
                    Agents <span>{team.agents.length}</span>
                    <ChevronRight className="ml-auto" />
                  </button>
                  <div className="tabs row">
                    <button
                      aria-pressed={!unread}
                      onClick={() => filter(false)}
                    >
                      All
                    </button>
                    <button aria-pressed={unread} onClick={() => filter(true)}>
                      Unread {list?.filter((t) => t.unread).length || ""}
                    </button>
                    <button
                      title="Pinned only"
                      aria-label="Pinned only"
                      className="ml-auto"
                      aria-pressed={pins}
                      onClick={() => onlyPins(!pins)}
                    >
                      <SlidersHorizontal />
                    </button>
                  </div>
                  <div className="scroll flex-1">
                    {!list ? (
                      Array.from({ length: 6 }, (_, i) => (
                        <div key={i} className="skeleton" />
                      ))
                    ) : !visible?.length ? (
                      <p className="text-center p-6">
                        {q
                          ? "No matching threads"
                          : unread
                            ? "No unread threads"
                            : pins
                              ? "No pinned threads"
                              : "No threads yet"}
                      </p>
                    ) : (
                      visible.map((t, i) => {
                        const last = t.messages.at(-1);
                        const s = session(t.id);
                        return (
                          <div key={t.id}>
                            {(i === 0 ||
                              t.pinned !== visible[i - 1].pinned) && (
                              <div className="group">
                                {t.pinned ? "Pinned" : "Threads"}
                              </div>
                            )}
                            <div
                              className={
                                "thread " +
                                (t.id === current?.id ? "selected" : "")
                              }
                              onContextMenu={(e) => {
                                e.preventDefault();
                                options(t);
                              }}
                            >
                              <button
                                className="choose"
                                onClick={() => open(t.id)}
                              >
                                <Face
                                  agent={person(team, t.agent)}
                                  size={36}
                                  mood={s.mood}
                                />
                                <span className="min-w-0 flex-1">
                                  <span className="threadname">
                                    <strong className="truncate">
                                      {t.title === "New thread"
                                        ? person(team, t.agent).name
                                        : t.title}
                                    </strong>
                                    {t.private && <LockKeyhole />}
                                    {t.pinned && <Pin />}
                                    {t.unread && <b />}
                                    <time>{stamp(t.updated)}</time>
                                  </span>
                                  <span className="truncate block muted">
                                    {s.current
                                      ? s.approval
                                        ? "Needs approval"
                                        : s.working
                                          ? "Working…"
                                          : "Thinking…"
                                      : s.draft.text
                                        ? "Draft · " + s.draft.text
                                        : (last?.text ?? "New thread")}
                                  </span>
                                </span>
                              </button>
                              <button
                                className="options"
                                title="Thread options"
                                aria-label={"Options for " + t.title}
                                onClick={() => options(t)}
                              >
                                <Ellipsis />
                              </button>
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                  <button
                    className="provider-status"
                    onClick={() => navigate(6)}
                  >
                    <span className={"dot " + (saved ? "ok" : "")} />
                    {saved ? "Manage providers" : "Connect a provider"}
                    <ChevronRight className="ml-auto" />
                  </button>
                </section>
              )}
              {current ? (
                <Chat
                  key={current.id}
                  team={team}
                  settings={studio}
                  thread={current}
                  session={session(current.id)}
                  saved={saved}
                  routes={routes}
                  selectModel={(model) => change(current, { model })}
                  online={online}
                  providers={() => navigate(6)}
                  privacy={() => change(current, { private: !current.private })}
                  preview={preview}
                  toggle={() => show(!preview)}
                  alert={alert}
                  imageSettings={() => morePage("Settings")}
                  refreshThread={reload}
                />
              ) : (
                <div className="m-auto">
                  {list && <button onClick={() => create()}>New thread</button>}
                </div>
              )}
            </>
          ) : page === 1 || page === 2 || page === 3 ? (
            <Automation
              page={page}
              team={team}
              go={navigate}
              open={open}
              chat={(list ?? []).flatMap((t) => {
                const s = sessions.current.get(t.id);
                return s?.current
                  ? [
                      {
                        id: t.id,
                        title: t.title,
                        status: s.approval
                          ? "Needs approval"
                          : s.status || "Working…",
                        stop: () => void s.stop(),
                      },
                    ]
                  : [];
              })}
            />
          ) : page === 5 ? (
            <Library open={open} report={() => navigate(1)} />
          ) : page === 8 ? (
            <MorePage page={panel} team={team} open={open} choose={setPanel} />
          ) : page === 7 ? (
            <TeamPage
              team={team}
              tab={tab}
              change={setTab}
              refresh={updateTeam}
              start={create}
              back={() => navigate(0)}
            />
          ) : page === 6 ? (
            <Providers
              routes={routes}
              refresh={refresh}
              back={() => navigate(0)}
            />
          ) : page === 4 ? (
            <Usage
              routes={routes}
              refresh={refresh}
              providers={() => navigate(6)}
            />
          ) : null}
        </motion.main>
      </div>
      {(target || help) && (
        <div
          className="scrim"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) close();
          }}
        >
          <div role="dialog" className="popup dialog">
            <div className="between">
              <strong className="truncate">
                {target?.title ?? "Keyboard shortcuts"}
              </strong>
              <button aria-label="Close dialog" onClick={close}>
                <X />
              </button>
            </div>
            {target ? (
              dialog === "delete" ? (
                <>
                  <p>Delete this thread and its attachments permanently?</p>
                  <div className="row">
                    <button autoFocus onClick={close}>
                      Cancel
                    </button>
                    <button
                      className="danger ml-auto"
                      onClick={() => change(target, "delete")}
                    >
                      <Trash2 />
                      Delete thread
                    </button>
                  </div>
                </>
              ) : dialog === "rename" ? (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    change(target, {
                      rename: String(new FormData(e.currentTarget).get("name")),
                    });
                  }}
                >
                  <input
                    name="name"
                    autoFocus
                    required
                    maxLength={80}
                    defaultValue={target.title}
                  />
                  <button className="primary">
                    <Check />
                    Save
                  </button>
                </form>
              ) : (
                <>
                  <button
                    onClick={() => change(target, { pin: !target.pinned })}
                  >
                    <Pin />
                    {target.pinned ? "Unpin" : "Pin"} thread
                  </button>
                  <button onClick={() => modal("rename")}>
                    <Pencil />
                    Rename
                  </button>
                  <button
                    className="danger"
                    disabled={!!session(target.id).current}
                    onClick={() => modal("delete")}
                  >
                    <Trash2 />
                    Delete
                  </button>
                </>
              )
            ) : (
              [
                ...pages.map((p, i) => [p, "Ctrl + " + (i + 1)]),
                ["Alternate navigation", "Ctrl + Shift + 1–8"],
                ["Search", "Ctrl + K"],
                ["Send or queue", "Enter"],
                ["New line", "Shift + Enter"],
              ].map(([n, k]) => (
                <div className="between py-2" key={n}>
                  {n}
                  <kbd>{k}</kbd>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}

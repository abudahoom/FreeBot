import { useEffect, useState } from "react";
import {
  Activity,
  AlertCircle,
  CalendarDays,
  Clock3,
  FileText,
  ListTodo,
  LoaderCircle,
  Play,
  Square,
  X,
} from "lucide-react";
import { Markdown } from "../threads/Markdown";
import type { Team } from "../team/team";
import {
  automate,
  empty,
  active,
  problem,
  date,
  type Run,
  type Snapshot,
} from "./api";
import { Schedules } from "./Schedules";
import { Workflows } from "./Workflows";
import "./automation.css";

export type Actions = (action: Record<string, unknown>) => Promise<unknown>;
const names = { 1: "Dashboard", 2: "Workflows", 3: "Schedules" } as const;
export function Automation({
  page,
  team,
  go,
  open,
  chat,
}: {
  page: 1 | 2 | 3;
  team: Team;
  go: (page: number) => void;
  open: (id: number) => void;
  chat: { id: number; title: string; status: string; stop: () => void }[];
}) {
  const [snap, set] = useState<Snapshot>(empty),
    [loading, wait] = useState(true),
    [error, fail] = useState(""),
    [inFlight, busy] = useState(false);
  const [output, view] = useState<{ name: string; text: string }>();
  useEffect(() => {
    let mounted = true;
    async function refresh() {
      try {
        const v = await automate<Snapshot>({ kind: "snapshot" });
        if (mounted && v) set(v);
      } catch (e) {
        if (mounted) fail(String(e));
      } finally {
        if (mounted) wait(false);
      }
    }
    void refresh();
    const timer = setInterval(() => {
      if (!document.hidden) void refresh();
    }, 1000);
    return () => {
      mounted = false;
      clearInterval(timer);
    };
  }, []);
  async function action(payload: Record<string, unknown>) {
    if (inFlight) throw Error("Please wait for the current change.");
    busy(true);
    fail("");
    try {
      const result = await automate(payload);
      set(await automate<Snapshot>({ kind: "snapshot" }));
      return result;
    } catch (e) {
      fail(String(e));
      throw e;
    } finally {
      busy(false);
    }
  }
  const call = (payload: Record<string, unknown>) =>
    void action(payload).catch(() => {});
  const show = async (run: Run) => {
    try {
      const text = await automate<string>({ kind: "output", id: run.id });
      view({ name: run.name, text });
    } catch (e) {
      fail(String(e));
    }
  };
  const running = snap.runs.filter(active),
    queued = snap.runs.filter((r) => r.status === "queued"),
    failed = snap.runs.filter(problem);
  return (
    <div className="autoPage">
      <header className="autoHead between">
        <div>
          <span className="autoKicker">Automation</span>
          <h1>{names[page]}</h1>
        </div>
        <div className="row">
          <span className="autoPill">
            <i />
            Local models
          </span>
          {page === 1 && (
            <button className="primary" onClick={() => go(3)}>
              <CalendarDays />
              Schedules
            </button>
          )}
        </div>
      </header>
      {error && (
        <div role="alert" className="autoError between">
          <span>{error}</span>
          <button aria-label="Dismiss error" onClick={() => fail("")}>
            <X />
          </button>
        </div>
      )}
      {loading ? (
        <div className="autoEmpty" role="status">
          <LoaderCircle />
          Loading automation…
        </div>
      ) : page === 3 ? (
        <Schedules
          data={snap}
          team={team}
          action={action}
          busy={inFlight}
          show={show}
        />
      ) : page === 2 ? (
        <Workflows
          data={snap}
          team={team}
          action={action}
          busy={inFlight}
          dashboard={() => go(1)}
        />
      ) : (
        <>
          <div className="autoStats">
            {[
              [Activity, "Running", running.length + chat.length, "Active now"],
              [ListTodo, "Queued", queued.length, "Waiting to start"],
              [AlertCircle, "Failed", failed.length, "Needs attention"],
              [FileText, "Usage today", snap.today.calls, "Requests · UTC"],
            ].map(([icon, label, num, hint]) => {
              const I = icon as typeof Clock3;
              return (
                <div className="autoCard autoStat" key={String(label)}>
                  <div className="between">
                    <span>{String(label)}</span>
                    <I />
                  </div>
                  <strong>{Number(num).toLocaleString()}</strong>
                  <small>{String(hint)}</small>
                </div>
              );
            })}
          </div>
          <section className="autoCard autoGroup">
            <h2>Running and queued</h2>
            {!running.length && !queued.length && !chat.length && (
              <div className="autoEmpty">
                <Activity />
                <strong>Nothing running</strong>
                <span>Start a workflow or schedule a report.</span>
              </div>
            )}
            {chat.map((t) => (
              <div className="autoRun between" key={t.id}>
                <button onClick={() => open(t.id)}>{t.title}</button>
                <span>{t.status}</span>
                <button className="outlined" onClick={t.stop}>
                  <Square />
                  Stop
                </button>
              </div>
            ))}
            {[...running, ...queued].map((r) => (
              <RunRow
                key={r.id}
                run={r}
                right={
                  r.status === "approval" ? (
                    <>
                      <button
                        className="outlined"
                        onClick={() =>
                          call({ kind: "decide", id: r.id, allow: false })
                        }
                      >
                        Deny
                      </button>
                      <button
                        className="primary"
                        onClick={() =>
                          call({ kind: "decide", id: r.id, allow: true })
                        }
                      >
                        Approve once
                      </button>
                    </>
                  ) : (
                    <button
                      className="outlined"
                      onClick={() => call({ kind: "stop", id: r.id })}
                    >
                      <Square />
                      Stop
                    </button>
                  )
                }
              />
            ))}
          </section>
          <section className="autoCard autoGroup">
            <h2>Recent failures</h2>
            {!failed.length && <p className="autoMuted">No failed jobs.</p>}
            {failed.slice(0, 12).map((r) => (
              <RunRow
                key={r.id}
                run={r}
                right={
                  ["failed", "interrupted"].includes(r.status) ? (
                    <button
                      className="outlined"
                      onClick={() => call({ kind: "retry", id: r.id })}
                    >
                      <Play />
                      Retry
                    </button>
                  ) : null
                }
              />
            ))}
          </section>
          <section className="autoCard autoGroup">
            <h2>Run history</h2>
            {snap.runs
              .filter((r) => !active(r) && r.status !== "queued")
              .slice(0, 24)
              .map((r) => (
                <RunRow
                  key={r.id}
                  run={r}
                  right={
                    r.output && (
                      <button className="outlined" onClick={() => show(r)}>
                        View report
                      </button>
                    )
                  }
                />
              ))}
            {!snap.runs.length && (
              <p className="autoMuted">Completed reports appear here.</p>
            )}
          </section>
        </>
      )}
      {output && (
        <div
          className="scrim"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) view(undefined);
          }}
        >
          <section
            className="popup autoReport"
            role="dialog"
            aria-label={output.name}
          >
            <header className="between">
              <h2>{output.name}</h2>
              <button aria-label="Close report" onClick={() => view(undefined)}>
                <X />
              </button>
            </header>
            <Markdown text={output.text} />
          </section>
        </div>
      )}
    </div>
  );
}
export function RunRow({
  run: r,
  right,
}: {
  run: Run;
  right?: React.ReactNode;
}) {
  return (
    <div className="autoRun between">
      <div>
        <strong>{r.name}</strong>
        <p>
          {r.error ||
            (r.scheduled ? "Schedule" : "Manual run") +
              " · " +
              date(r.created) +
              (r.started && active(r)
                ? " · " +
                  Math.max(0, Math.floor((Date.now() - r.started) / 1000)) +
                  "s elapsed"
                : "")}
        </p>
      </div>
      <div className="row">
        <span className={"autoBadge " + (problem(r) ? "bad" : "")}>
          {r.status === "approval" ? "Needs approval" : r.status}
        </span>
        {right}
      </div>
    </div>
  );
}

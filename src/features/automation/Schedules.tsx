import { useEffect, useState } from "react";
import { CalendarDays, ChevronLeft, ChevronRight, Plus, X } from "lucide-react";
import {
  automate,
  date,
  type Rule,
  type Run,
  type Schedule,
  type Snapshot,
} from "./api";
import type { Team } from "../team/team";
import type { Actions } from "./Automation";

const calendarModes = ["Day", "Week", "Month"] as const;
type Mode = (typeof calendarModes)[number];
const day = (ms: number) => new Date(ms).toDateString();
const add = (from: Date, offset: number) =>
  new Date(from.getFullYear(), from.getMonth(), from.getDate() + offset);
const pad = (n: number) => String(n).padStart(2, "0");
const local = (ms: number) => {
  const d = new Date(ms);
  return (
    d.getFullYear() +
    "-" +
    pad(d.getMonth() + 1) +
    "-" +
    pad(d.getDate()) +
    "T" +
    pad(d.getHours()) +
    ":" +
    pad(d.getMinutes())
  );
};
const fresh = (agent: number): Schedule => ({
  name: "",
  target: "agent",
  target_id: agent,
  prompt: "",
  repeat: {
    kind: "once",
    value: Math.ceil((Date.now() + 120000) / 60000) * 60000,
  },
  timezone: "Asia/Riyadh",
  catchup: true,
  enabled: true,
  limits: { seconds: 180, tokens: 512 },
});
function Editor({
  initial,
  id,
  data,
  team,
  action,
  close,
  busy,
}: {
  initial: Schedule;
  id?: number;
  data: Snapshot;
  team: Team;
  action: Actions;
  close: () => void;
  busy: boolean;
}) {
  const [config, set] = useState(initial),
    [preview, show] = useState<number[]>([]),
    [warning, warn] = useState(""),
    [remove, confirm] = useState(false);
  const [pattern, mode] = useState(
    initial.repeat.kind === "once" ? "once" : "cron",
  );
  const [once, setOnce] = useState(
    local(
      initial.repeat.kind === "once"
        ? initial.repeat.value
        : Date.now() + 120000,
    ),
  );
  const [clock, setClock] = useState("09:00"),
    [weekday, setDay] = useState("1");
  const [cron, setCron] = useState(
    initial.repeat.kind === "cron" ? initial.repeat.value : "0 9 * * 1-5",
  );
  function build(): Schedule {
    const [hour, minute] = clock.split(":").map(Number);
    return {
      ...config,
      repeat:
        pattern === "once"
          ? { kind: "once", value: new Date(once).getTime() }
          : {
              kind: "cron",
              value:
                pattern === "cron"
                  ? cron
                  : minute +
                    " " +
                    hour +
                    " * * " +
                    (pattern === "daily" ? "*" : weekday),
            },
    };
  }
  function edit<K extends keyof Schedule>(key: K, value: Schedule[K]) {
    set({ ...config, [key]: value });
    show([]);
  }
  async function run(job: () => Promise<unknown>) {
    warn("");
    try {
      await job();
    } catch (e) {
      warn(String(e));
    }
  }
  return (
    <div
      className="scrim autoDrawer"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <form
        className="popup autoEditor"
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            await action({ kind: "save_schedule", id, schedule: build() });
            close();
          });
        }}
      >
        <header className="between">
          <h2>{id ? "Edit schedule" : "New schedule"}</h2>
          <button type="button" onClick={close} aria-label="Close scheduler">
            <X />
          </button>
        </header>
        <label>
          Name
          <input
            required
            maxLength={80}
            placeholder="Weekly project digest"
            value={config.name}
            onChange={(e) => edit("name", e.target.value)}
          />
        </label>
        <div className="autoFormRow">
          <label>
            Run
            <select
              value={config.target}
              onChange={(e) => {
                const target = e.target.value as Schedule["target"];
                set({
                  ...config,
                  target,
                  target_id:
                    (target === "agent" ? team.agents : data.workflows)[0]
                      ?.id ?? 0,
                });
                show([]);
              }}
            >
              <option value="agent">Agent</option>
              <option value="workflow" disabled={!data.workflows.length}>
                Workflow
              </option>
            </select>
          </label>
          <label>
            Target
            <select
              required
              value={config.target_id}
              onChange={(e) => edit("target_id", Number(e.target.value))}
            >
              {config.target === "agent"
                ? team.agents.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name}
                    </option>
                  ))
                : data.workflows.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.graph.name}
                    </option>
                  ))}
            </select>
          </label>
        </div>
        <label>
          {config.target === "agent"
            ? "Report prompt"
            : "Workflow input (optional)"}
          <textarea
            required={config.target === "agent"}
            rows={3}
            maxLength={3500}
            placeholder="Draft a short weekly planning report."
            value={config.prompt}
            onChange={(e) => edit("prompt", e.target.value)}
          />
        </label>
        <div className="autoFormRow">
          <label>
            Repeat
            <select
              value={pattern}
              onChange={(e) => {
                mode(e.target.value);
                show([]);
              }}
            >
              <option value="once">Once</option>
              <option value="daily">Daily</option>
              <option value="weekly">Weekly</option>
              <option value="cron">Cron</option>
            </select>
          </label>
          {pattern !== "once" && (
            <label>
              Time zone
              <input
                required
                value={config.timezone}
                placeholder="Asia/Riyadh"
                onChange={(e) => edit("timezone", e.target.value)}
              />
            </label>
          )}
        </div>
        {pattern === "once" ? (
          <label>
            Run at · this PC’s time zone
            <input
              type="datetime-local"
              required
              value={once}
              onChange={(e) => {
                setOnce(e.target.value);
                show([]);
              }}
            />
          </label>
        ) : pattern === "cron" ? (
          <label>
            Cron expression
            <input
              required
              value={cron}
              onChange={(e) => {
                setCron(e.target.value);
                show([]);
              }}
            />
            <small>Minute, hour, day of month, month, day of week</small>
          </label>
        ) : (
          <div className="autoFormRow">
            <label>
              Time
              <input
                type="time"
                required
                value={clock}
                onChange={(e) => {
                  setClock(e.target.value);
                  show([]);
                }}
              />
            </label>
            {pattern === "weekly" && (
              <label>
                Day
                <select
                  value={weekday}
                  onChange={(e) => {
                    setDay(e.target.value);
                    show([]);
                  }}
                >
                  {[
                    "Sunday",
                    "Monday",
                    "Tuesday",
                    "Wednesday",
                    "Thursday",
                    "Friday",
                    "Saturday",
                  ].map((d, i) => (
                    <option key={d} value={i}>
                      {d}
                    </option>
                  ))}
                </select>
              </label>
            )}
          </div>
        )}
        <div className="autoFormRow">
          <label>
            Time cap (seconds)
            <input
              type="number"
              min={15}
              max={600}
              required
              value={config.limits.seconds}
              onChange={(e) =>
                edit("limits", {
                  ...config.limits,
                  seconds: Number(e.target.value),
                })
              }
            />
          </label>
          <label>
            Output token cap
            <input
              type="number"
              min={32}
              max={4096}
              required
              value={config.limits.tokens}
              onChange={(e) =>
                edit("limits", {
                  ...config.limits,
                  tokens: Number(e.target.value),
                })
              }
            />
          </label>
        </div>
        <label>
          Missed runs
          <select
            value={config.catchup ? "once" : "skip"}
            onChange={(e) => edit("catchup", e.target.value === "once")}
          >
            <option value="once">Catch up once</option>
            <option value="skip">Skip missed runs</option>
          </select>
        </label>
        <label className="autoCheck">
          <input
            type="checkbox"
            checked={config.enabled}
            onChange={(e) => edit("enabled", e.target.checked)}
          />
          Enabled
        </label>
        <p className="autoMuted">
          Reports use an enabled local Ollama model. Tool access is disabled for
          automation.
        </p>
        {warning && (
          <p className="autoError" role="alert">
            {warning}
          </p>
        )}
        <div className="row">
          <button
            type="button"
            className="outlined"
            disabled={busy}
            onClick={() =>
              void run(async () =>
                show(
                  await automate<number[]>({
                    kind: "preview",
                    schedule: build(),
                  }),
                ),
              )
            }
          >
            Preview next runs
          </button>
          <button className="primary" disabled={busy}>
            Save schedule
          </button>
        </div>
        {preview.map((t) => (
          <p className="autoMuted" key={t}>
            {date(t, pattern === "once" ? undefined : config.timezone)}
          </p>
        ))}
        {id && (
          <div className="row autoRemove">
            {remove && <span>Remove this schedule?</span>}
            <button
              type="button"
              className="danger"
              disabled={busy}
              onClick={() => {
                if (!remove) {
                  confirm(true);
                  return;
                }
                void run(async () => {
                  await action({ kind: "remove_schedule", id });
                  close();
                });
              }}
            >
              {remove ? "Confirm removal" : "Remove"}
            </button>
          </div>
        )}
      </form>
    </div>
  );
}

export function Schedules({
  data,
  team,
  action,
  busy,
  show,
}: {
  data: Snapshot;
  team: Team;
  action: Actions;
  busy: boolean;
  show: (r: Run) => void;
}) {
  const [range, set] = useState<Mode>("Week"),
    [anchor, move] = useState(new Date()),
    [edit, pick] = useState<Rule | "new">();
  const start =
    range === "Day"
      ? add(anchor, 0)
      : range === "Week"
        ? add(anchor, -anchor.getDay())
        : new Date(anchor.getFullYear(), anchor.getMonth(), 1);
  const gridStart = range === "Month" ? add(start, -start.getDay()) : start;
  const days = Array.from(
    { length: range === "Month" ? 42 : range === "Week" ? 7 : 1 },
    (_, i) => add(gridStart, i),
  );
  const from = gridStart.getTime(),
    until = add(gridStart, days.length).getTime();
  const version = JSON.stringify(
    data.schedules.map((r) => [
      r.id,
      r.next,
      r.config.repeat,
      r.config.timezone,
    ]),
  );
  const [calendar, setCalendar] = useState<{ id: number; time: number }[]>();
  useEffect(() => {
    let current = true;
    void automate<{ id: number; time: number }[]>({
      kind: "calendar",
      from,
      until,
    })
      .then((v) => {
        if (current) setCalendar(v);
      })
      .catch(() => {
        if (current) setCalendar(undefined);
      });
    return () => {
      current = false;
    };
  }, [from, until, version]);
  const entries = calendar
    ? calendar.flatMap((x) => {
        const rule = data.schedules.find((r) => r.id === x.id);
        return rule ? [{ rule, time: x.time }] : [];
      })
    : data.schedules.flatMap((rule) =>
        rule.future.map((time) => ({ rule, time })),
      );
  const moveBy = (dir: number) =>
    move(
      range === "Month"
        ? new Date(anchor.getFullYear(), anchor.getMonth() + dir, 1)
        : add(anchor, dir * (range === "Week" ? 7 : 1)),
    );
  const summary = new Intl.DateTimeFormat(
    undefined,
    range === "Month"
      ? { month: "long", year: "numeric" }
      : { dateStyle: "medium" },
  ).format(start);
  return (
    <>
      <div className="autoSchedule">
        <section className="autoCard autoCalendar">
          <header className="between">
            <div className="row">
              <button
                title="Previous period"
                aria-label="Previous period"
                onClick={() => moveBy(-1)}
              >
                <ChevronLeft />
              </button>
              <button
                title="Next period"
                aria-label="Next period"
                onClick={() => moveBy(1)}
              >
                <ChevronRight />
              </button>
              <h2>{summary}</h2>
              <button className="outlined" onClick={() => move(new Date())}>
                Today
              </button>
            </div>
            <div className="autoSegment">
              {calendarModes.map((m) => (
                <button
                  aria-pressed={range === m}
                  key={m}
                  onClick={() => set(m)}
                >
                  {m}
                </button>
              ))}
            </div>
          </header>
          <div className={"calendarGrid " + range.toLowerCase()}>
            {days.map((d) => {
              const key = d.toDateString();
              const items = entries.filter((e) => day(e.time) === key);
              const events = data.runs.filter(
                (r) => r.scheduled && day(r.created) === key,
              );
              return (
                <article
                  key={key}
                  className={day(Date.now()) === key ? "today" : ""}
                >
                  <div className="calendarDay">
                    {new Intl.DateTimeFormat(undefined, {
                      weekday: "short",
                    }).format(d)}{" "}
                    <strong>{d.getDate()}</strong>
                  </div>
                  {items.map(({ rule, time }) => (
                    <button
                      key={rule.id + "-" + time}
                      title={rule.config.name}
                      onClick={() => pick(rule)}
                    >
                      <ClockText at={time} /> <span>{rule.config.name}</span>
                    </button>
                  ))}
                  {events.slice(0, 8).map((r) => (
                    <button
                      key={r.id}
                      title={r.name + " · " + r.status}
                      disabled={!r.output}
                      className={"calendarRun " + r.status}
                      onClick={() => show(r)}
                    >
                      <span>{r.name}</span>
                      <small>{r.status}</small>
                    </button>
                  ))}
                </article>
              );
            })}
          </div>
        </section>
        <aside className="autoCard upcoming">
          <div className="between">
            <h2>Upcoming</h2>
            <button className="primary" onClick={() => pick("new")}>
              <Plus />
              New
            </button>
          </div>
          {data.schedules.length === 0 && (
            <div className="autoEmpty">
              <CalendarDays />
              <strong>Schedule your first run</strong>
              <span>FreeBot can keep running in the tray.</span>
            </div>
          )}
          {data.schedules.map((r) => (
            <button key={r.id} className="upNext" onClick={() => pick(r)}>
              <CalendarDays />
              <span>
                <strong>{r.config.name}</strong>
                <small>
                  {r.next
                    ? date(
                        r.next,
                        r.config.repeat.kind === "once"
                          ? undefined
                          : r.config.timezone,
                      )
                    : r.config.enabled
                      ? "Finished"
                      : "Paused"}
                </small>
              </span>
            </button>
          ))}
        </aside>
      </div>
      {edit && (
        <Editor
          key={edit === "new" ? "new" : edit.id}
          id={edit === "new" ? undefined : edit.id}
          initial={edit === "new" ? fresh(team.agents[0].id) : edit.config}
          data={data}
          team={team}
          close={() => pick(undefined)}
          action={action}
          busy={busy}
        />
      )}
    </>
  );
}
function ClockText({ at }: { at: number }) {
  return (
    <small>
      {new Date(at).toLocaleTimeString(undefined, {
        hour: "numeric",
        minute: "2-digit",
      })}
    </small>
  );
}

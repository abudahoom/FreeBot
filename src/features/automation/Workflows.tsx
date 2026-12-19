import { useState } from "react";
import {
  ReactFlow,
  Background,
  Controls,
  Handle,
  Position,
  type Node,
  type NodeProps,
  type NodeChange,
  type Connection,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import {
  Bot,
  FileText,
  GitBranch,
  Play,
  Plus,
  Save,
  ShieldCheck,
  Workflow as FlowIcon,
} from "lucide-react";
import {
  active,
  type Snapshot,
  type GraphNode,
  type Workflow,
  type Limits,
} from "./api";
import type { Actions } from "./Automation";
import type { Team } from "../team/team";
const labels = {
  trigger: "Trigger",
  agent: "Agent",
  condition: "Condition",
  approval: "Approval",
  output: "Output",
} as const;
const icons = {
  trigger: Play,
  agent: Bot,
  condition: GitBranch,
  approval: ShieldCheck,
  output: FileText,
};
const options = ["agent", "condition", "approval", "output"] as const;
type Kind = GraphNode["kind"];
type Canvas = Node<
  { kind: Kind; subtitle: string; running: boolean; selected: boolean },
  "step"
>;
function Card({ data }: NodeProps<Canvas>) {
  const I = icons[data.kind];
  return (
    <div
      className={
        "graphNode" +
        (data.selected ? " selected" : "") +
        (data.running ? " running" : "")
      }
    >
      {data.kind !== "trigger" && (
        <Handle type="target" position={Position.Left} />
      )}
      <div className="row">
        <I />
        <strong>{labels[data.kind]}</strong>
      </div>
      <p>{data.subtitle}</p>
      {data.kind === "condition" ? (
        <>
          <Handle
            type="source"
            position={Position.Right}
            id="yes"
            style={{ top: "35%" }}
          />
          <Handle
            type="source"
            position={Position.Right}
            id="no"
            style={{ top: "76%" }}
          />
          <span className="branch yes">Yes</span>
          <span className="branch no">No</span>
        </>
      ) : (
        data.kind !== "output" && (
          <Handle type="source" position={Position.Right} id="next" />
        )
      )}
    </div>
  );
}
const types = { step: Card };
const template = (agent: number, review = false): Workflow => ({
  name: review ? "Review a report" : "Draft a report",
  nodes: [
    { id: 1, x: 0, y: 70, kind: "trigger", next: 2 },
    {
      id: 2,
      x: 270,
      y: 70,
      kind: "agent",
      agent,
      prompt: review
        ? "Review the supplied notes and draft a short report with next steps."
        : "Draft a concise planning report with three practical next steps.",
      next: review ? 4 : 3,
    },
    ...(review
      ? [
          {
            id: 4,
            x: 540,
            y: 70,
            kind: "approval" as const,
            next: 3,
            title: "Publish the report to local run history?",
          },
        ]
      : []),
    { id: 3, x: review ? 810 : 540, y: 70, kind: "output" },
  ],
});
function initial(
  kind: (typeof options)[number],
  id: number,
  agent: number,
): GraphNode {
  const pos = { id, x: 260, y: 200 + id * 20 };
  switch (kind) {
    case "agent":
      return { ...pos, kind, agent, prompt: "", next: 0 };
    case "condition":
      return { ...pos, kind, contains: "", yes: 0, no: 0 };
    case "approval":
      return { ...pos, kind, title: "Review before continuing", next: 0 };
    case "output":
      return { ...pos, kind };
  }
}
const connections = (n: GraphNode): [string, number][] =>
  n.kind === "condition"
    ? [
        ["yes", n.yes],
        ["no", n.no],
      ]
    : "next" in n
      ? [["next", n.next]]
      : [];
export function Workflows({
  data,
  team,
  action,
  busy,
  dashboard,
}: {
  data: Snapshot;
  team: Team;
  action: Actions;
  busy: boolean;
  dashboard: () => void;
}) {
  const [draft, set] = useState<Workflow>(),
    [id, choose] = useState<number>(),
    [selected, select] = useState(1),
    [kind, setKind] = useState<(typeof options)[number]>("agent"),
    [error, fail] = useState(""),
    [dirty, mark] = useState(false);
  const [input, prompt] = useState(""),
    [limits, cap] = useState<Limits>({ seconds: 180, tokens: 960 });
  const node = draft?.nodes.find((n) => n.id === selected),
    run = data.runs.find(
      (r) => r.workflow === id && r.workflow !== null && active(r),
    );
  function edit(w: Workflow) {
    set(w);
    mark(true);
  }
  function load(w: Workflow, current?: number) {
    if (dirty && !window.confirm("Discard unsaved workflow changes?")) return;
    set(structuredClone(w));
    choose(current);
    select(w.nodes[0]?.id ?? 1);
    mark(!current);
    fail("");
  }
  function touch(n: GraphNode) {
    if (draft)
      edit({
        ...draft,
        nodes: draft.nodes.map((x) => (x.id === n.id ? n : x)),
      });
  }
  function link(from: number, port: string, to: number) {
    const source = draft?.nodes.find((n) => n.id === from);
    if (!source || from === to) return;
    if (source.kind === "condition")
      touch({ ...source, [port === "no" ? "no" : "yes"]: to });
    else if ("next" in source) touch({ ...source, next: to });
  }
  function connect(edge: Connection) {
    link(Number(edge.source), edge.sourceHandle ?? "next", Number(edge.target));
  }
  function changes(items: NodeChange<Canvas>[]) {
    if (!draft) return;
    let reposition = false;
    const adjusted = draft.nodes.map((n) => {
      const moved = items.find(
        (x) => x.type === "position" && x.id === String(n.id),
      );
      if (moved?.type === "position" && moved.position) {
        reposition = true;
        return { ...n, x: moved.position.x, y: moved.position.y };
      }
      return n;
    });
    if (reposition) edit({ ...draft, nodes: adjusted });
  }
  async function save() {
    if (!draft) return;
    fail("");
    try {
      const saved = await action({
        kind: "save_workflow",
        id,
        workflow: draft,
      });
      choose(Number(saved));
      mark(false);
    } catch (e) {
      fail(String(e));
    }
  }
  async function start() {
    if (!id || dirty) return;
    fail("");
    try {
      await action({ kind: "run_workflow", id, prompt: input, limits });
      fail("");
    } catch (e) {
      fail(String(e));
    }
  }
  function remove() {
    if (!node || !draft || node.kind === "trigger") return;
    edit({
      ...draft,
      nodes: draft.nodes
        .filter((n) => n.id !== node.id)
        .map((n) => {
          if (n.kind === "condition")
            return {
              ...n,
              yes: n.yes === node.id ? 0 : n.yes,
              no: n.no === node.id ? 0 : n.no,
            };
          if ("next" in n && n.next === node.id) return { ...n, next: 0 };
          return n;
        }),
    });
    select(draft.nodes.find((n) => n.kind === "trigger")?.id ?? 1);
  }
  return (
    <div className="autoFlows">
      <aside className="autoCard flowList">
        <h2>Saved workflows</h2>
        <button
          className="primary"
          onClick={() => load(template(team.agents[0].id))}
        >
          <Plus />
          New workflow
        </button>
        {data.workflows.map((f) => (
          <button
            className="flowItem"
            key={f.id}
            aria-pressed={id === f.id}
            onClick={() => load(f.graph, f.id)}
          >
            <FlowIcon />
            <span>{f.graph.name}</span>
          </button>
        ))}
        <small>Templates</small>
        <button
          className="flowItem"
          onClick={() => load(template(team.agents[0].id))}
        >
          Draft a report
        </button>
        <button
          className="flowItem"
          onClick={() => load(template(team.agents[0].id, true))}
        >
          Review a report
        </button>
      </aside>
      {!draft ? (
        <div className="autoCard autoEmpty">
          <FlowIcon />
          <strong>No workflow open</strong>
          <span>Start with a template or create a workflow.</span>
        </div>
      ) : (
        <>
          <section className="autoCard flowEditor">
            <header className="between">
              <input
                aria-label="Workflow name"
                value={draft.name}
                maxLength={80}
                onChange={(e) => edit({ ...draft, name: e.target.value })}
              />
              <button
                className="primary"
                disabled={busy || !dirty}
                onClick={() => void save()}
              >
                <Save />
                Save
              </button>
            </header>
            {error && (
              <p role="alert" className="autoError">
                {error}
              </p>
            )}
            <ReactFlow<Canvas>
              key={id ?? "draft"}
              nodes={draft.nodes.map((n) => ({
                id: String(n.id),
                position: { x: n.x, y: n.y },
                type: "step",
                data: {
                  kind: n.kind,
                  selected: n.id === selected,
                  running: n.id === run?.node,
                  subtitle:
                    n.kind === "agent"
                      ? (team.agents.find((a) => a.id === n.agent)?.name ??
                        "Choose agent")
                      : n.kind === "condition"
                        ? n.contains || "Contains text"
                        : n.kind === "approval"
                          ? n.title
                          : n.kind === "trigger"
                            ? "Manual or scheduled start"
                            : "Save text to run history",
                },
              }))}
              nodeTypes={types}
              edges={draft.nodes.flatMap((n) =>
                connections(n)
                  .filter(([, to]) => to !== 0)
                  .map(([port, to]) => ({
                    id: n.id + "-" + port,
                    source: String(n.id),
                    sourceHandle: port,
                    target: String(to),
                    animated: n.id === run?.node,
                  })),
              )}
              onConnect={connect}
              onNodesChange={changes}
              onNodeClick={(_, n) => select(Number(n.id))}
              nodesConnectable
              elementsSelectable={false}
              deleteKeyCode={null}
              colorMode="dark"
              fitView
              minZoom={0.18}
              maxZoom={1.4}
            >
              <Background gap={16} size={1} />
              <Controls showInteractive={false} />
            </ReactFlow>
            <footer className="row">
              <select
                aria-label="Node type"
                value={kind}
                onChange={(e) => setKind(e.target.value as typeof kind)}
              >
                {options.map((k) => (
                  <option key={k} value={k}>
                    {labels[k]}
                  </option>
                ))}
              </select>
              <button
                className="outlined"
                disabled={draft.nodes.length >= 12}
                onClick={() => {
                  const n = initial(
                    kind,
                    Math.max(...draft.nodes.map((n) => n.id)) + 1,
                    team.agents[0].id,
                  );
                  edit({ ...draft, nodes: [...draft.nodes, n] });
                  select(n.id);
                }}
              >
                <Plus />
                Add step
              </button>
            </footer>
          </section>
          <aside className="autoCard inspector">
            <h2>{node ? labels[node.kind] : "Select a step"}</h2>
            {node?.kind === "agent" && (
              <>
                <label>
                  Agent
                  <select
                    value={node.agent}
                    onChange={(e) =>
                      touch({ ...node, agent: Number(e.target.value) })
                    }
                  >
                    {team.agents.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Report prompt
                  <textarea
                    rows={4}
                    maxLength={3500}
                    value={node.prompt}
                    onChange={(e) => touch({ ...node, prompt: e.target.value })}
                  />
                </label>
              </>
            )}
            {node?.kind === "condition" && (
              <label>
                Previous text contains
                <input
                  value={node.contains}
                  maxLength={140}
                  onChange={(e) => touch({ ...node, contains: e.target.value })}
                />
              </label>
            )}
            {node?.kind === "approval" && (
              <>
                <label>
                  Approval message
                  <input
                    value={node.title}
                    maxLength={140}
                    onChange={(e) => touch({ ...node, title: e.target.value })}
                  />
                </label>
                <small>Scheduled runs stop here.</small>
              </>
            )}
            {node &&
              connections(node).map(([port, to]) => (
                <label key={port}>
                  {port === "next"
                    ? "Next step"
                    : port === "yes"
                      ? "If yes"
                      : "If no"}
                  <select
                    value={to}
                    onChange={(e) =>
                      link(node.id, port, Number(e.target.value))
                    }
                  >
                    <option value={0}>Unconnected</option>
                    {draft.nodes
                      .filter((n) => n.id !== node.id && n.kind !== "trigger")
                      .map((n) => (
                        <option value={n.id} key={n.id}>
                          {labels[n.kind]} · {n.id}
                        </option>
                      ))}
                  </select>
                </label>
              ))}
            {node && node.kind !== "trigger" && (
              <button className="danger" onClick={remove}>
                Remove step
              </button>
            )}
            <div className="runSettings">
              <h2>Run workflow</h2>
              <label>
                Input (optional)
                <textarea
                  rows={2}
                  maxLength={3500}
                  value={input}
                  onChange={(e) => prompt(e.target.value)}
                />
              </label>
              <div className="autoFormRow">
                <label>
                  Seconds
                  <input
                    type="number"
                    min={15}
                    max={600}
                    value={limits.seconds}
                    onChange={(e) =>
                      cap({ ...limits, seconds: Number(e.target.value) })
                    }
                  />
                </label>
                <label>
                  Tokens
                  <input
                    type="number"
                    min={32}
                    max={4096}
                    value={limits.tokens}
                    onChange={(e) =>
                      cap({ ...limits, tokens: Number(e.target.value) })
                    }
                  />
                </label>
              </div>
              <button
                className="primary"
                disabled={!id || busy || dirty || !!run}
                onClick={() => void start()}
              >
                <Play />
                Run
              </button>
              <button className="outlined" onClick={dashboard}>
                View runs
              </button>
            </div>
          </aside>
        </>
      )}
    </div>
  );
}

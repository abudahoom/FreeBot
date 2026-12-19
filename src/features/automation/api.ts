import { invoke } from "@tauri-apps/api/core";
export type Limits = { seconds: number; tokens: number };
export type Repeat =
  { kind: "once"; value: number } | { kind: "cron"; value: string };
export type Schedule = {
  name: string;
  target: "agent" | "workflow";
  target_id: number;
  prompt: string;
  repeat: Repeat;
  timezone: string;
  catchup: boolean;
  enabled: boolean;
  limits: Limits;
};
export type Rule = {
  id: number;
  config: Schedule;
  next: number | null;
  future: number[];
};
type Position = { id: number; x: number; y: number };
export type GraphNode = Position &
  (
    | { kind: "trigger"; next: number }
    | { kind: "agent"; agent: number; prompt: string; next: number }
    | { kind: "condition"; contains: string; yes: number; no: number }
    | { kind: "approval"; title: string; next: number }
    | { kind: "output" }
  );
export type Workflow = { name: string; nodes: GraphNode[] };
export type Flow = { id: number; graph: Workflow };
export type Run = {
  id: number;
  schedule: number | null;
  workflow: number | null;
  name: string;
  scheduled: boolean;
  status: string;
  created: number;
  started: number | null;
  ended: number | null;
  node: number | null;
  error: string | null;
  tokens: number;
  output: boolean;
};
export type Snapshot = {
  schedules: Rule[];
  workflows: Flow[];
  runs: Run[];
  today: { calls: number; tokens: number };
};
export const empty: Snapshot = {
  schedules: [],
  workflows: [],
  runs: [],
  today: { calls: 0, tokens: 0 },
};
export const automate = <T = void>(action: Record<string, unknown>) =>
  invoke<T>("automate", { action });
export const active = (run: Run) =>
  ["running", "approval"].includes(run.status);
export const problem = (run: Run) =>
  ["failed", "blocked", "interrupted"].includes(run.status);
export const date = (ms: number, tz?: string) =>
  new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
    timeZone: tz,
  }).format(ms);

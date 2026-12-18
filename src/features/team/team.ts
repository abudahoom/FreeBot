import { invoke } from "@tauri-apps/api/core";
export type Profile = {
  id: number;
  name: string;
  color: string;
  prompt: string;
  model: string | null;
  workspace: string | null;
};
export type Server = {
  id: number;
  name: string;
  transport: "stdio" | "https";
  endpoint: string;
  tools: { name: string; description?: string; inputSchema: unknown }[];
  grants: [number, string][];
};
export type Task =
  | { kind: "read" | "write"; path: string }
  | { kind: "handoff"; agent: number }
  | { kind: "mcp"; server: number; tool: string; args: unknown };
export type Team = {
  agents: Profile[];
  servers: Server[];
  calls: {
    id: number;
    agent: number;
    target: string;
    status: string;
    started: number;
    finished: number | null;
    undo: boolean;
  }[];
};
export const nova: Profile = {
  id: 1,
  name: "Nova",
  color: "#8b7cf6",
  prompt: "",
  model: null,
  workspace: null,
};
export const empty: Team = { agents: [nova], servers: [], calls: [] };
export const person = (team: Team, id?: number) =>
  team.agents.find((a) => a.id === id) ?? nova;
export const manage = <T = void>(action: Record<string, unknown>) =>
  invoke<T>("manage", { action });
export const loadTeam = () => manage<Team>({ kind: "list" });
export const taskLabel = (team: Team, t: Task) =>
  t.kind === "handoff"
    ? "Ask " + person(team, t.agent).name
    : t.kind === "mcp"
      ? t.tool
      : (t.kind === "read" ? "Read " : "Write ") + t.path;

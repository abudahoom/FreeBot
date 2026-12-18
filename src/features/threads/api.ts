import type { Task } from "../team/team";
import { Channel, invoke } from "@tauri-apps/api/core";
export type FileText = { name: string; text: string };
export type Draft = { task?: Task; text: string; file: FileText | null };
export type Route = {
  provider: string;
  enabled: boolean;
  model: string;
  key: boolean;
  ready: boolean;
  local_models?: string[];
  cooldown: number;
  checked: number | null;
  used: number | null;
  resets: number | null;
  secondary: number | null;
  secondary_reset: number | null;
};
export type Sample = {
  agent?: string;
  provider: string;
  model: string;
  day: number;
  requests: number;
  success: number;
  input: number | null;
  output: number | null;
  reported: number;
};
export type StreamEvent =
  | { kind: "delta" | "status"; text: string }
  | { kind: "permission"; run: number; detail: string }
  | { kind: "waiting" | "working"; text: string }
  | { kind: "clear" }
  | { kind: "approval"; run: number };
export type Message = Draft & {
  agent?: number;
  private?: boolean;
  role: "model" | "user";
  at: number;
  model?: string;
  notice?: string;
};
export type Thread = {
  agent?: number;
  id: number;
  title: string;
  model?: string | null;
  private: boolean;
  pinned: boolean;
  unread: boolean;
  updated: number;
  messages: Message[];
};
export type Change =
  | "read"
  | "delete"
  | { private: boolean }
  | { pin: boolean }
  | { model: string | null }
  | { rename: string };
export const api = {
  threads: () => invoke<Thread[]>("threads"),
  create: () => invoke<number>("create_thread"),
  change: (id: number, change: Change) =>
    invoke<void>("change_thread", { id, change }),
  file: () => invoke<FileText | null>("pick_text"),
  routing: () => invoke<Route[]>("routing"),
  usage: () => invoke<Sample[]>("usage"),
  decide: (run: number, allow: boolean) =>
    invoke<void>("decide", { run, allow }),
  configure: (routes: Route[]) =>
    invoke<void>("configure", {
      settings: routes.map(({ provider, model, enabled }) => ({
        provider,
        model,
        enabled,
      })),
    }),
  credential: (
    provider: string,
    action:
      | "status"
      | "remove"
      | "test"
      | { save: { key: string; free_project: boolean } },
  ) => invoke<boolean>("credential", { provider, action }),
  stop: (id: number) => invoke<void>("stop_turn", { id }),
  send(
    id: number,
    input: Draft,
    delta: (s: string) => void,
    event?: (e: StreamEvent) => void,
  ) {
    const stream = new Channel<StreamEvent>();
    stream.onmessage = (e) => (e.kind === "delta" ? delta(e.text) : event?.(e));
    return invoke<void>("send_turn", {
      id,
      input: { text: input.text, file: input.file },
      task: input.task ?? null,
      stream,
    });
  },
};
export const blank: Draft = { text: "", file: null };
export const hasContent = (d: Draft) => !!(d.file || d.text.trim());
export const matches = (t: Thread, s: string) =>
  [t.title, ...t.messages.flatMap((m) => [m.text, m.file?.name])].some((v) =>
    v?.toLocaleLowerCase().includes(s.toLocaleLowerCase().trim()),
  );

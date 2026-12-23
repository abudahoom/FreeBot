import { invoke } from "@tauri-apps/api/core";
export const media = <T = void>(action: Record<string, unknown>) =>
  invoke<T>("media", { action });
export type Provider = "cloudflare" | "comfy" | "gemini" | "openai";
export const providers: Record<Provider, string> = {
  cloudflare: "Cloudflare Workers AI",
  comfy: "Local ComfyUI",
  gemini: "Gemini Nano Banana · Paid",
  openai: "OpenAI Images · Paid",
};
export type Item = {
  id: number;
  thread: number | null;
  run: number | null;
  kind: "image" | "document" | "report";
  title: string;
  prompt: string;
  source: string;
  private: boolean;
  created: number;
  bytes: number;
};
export type Body = { url?: string; text?: string };
export type Settings = {
  cloudflare_account: string;
  cloudflare_free: boolean;
  checkpoint: string;
  theme: string;
};
export type Config = {
  config: Settings;
  credentials: Record<Exclude<Provider, "comfy">, boolean>;
};
export type Note = {
  id: number | null;
  agent: number;
  kind: "memory" | "skill";
  name: string;
  text: string;
  private: boolean;
  enabled: boolean;
};
export type Log = {
  kind: string;
  status: string;
  created: number;
  thread: number | null;
};
export const date = (ms: number) =>
  new Date(ms).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });

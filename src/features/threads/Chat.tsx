import { useEffect, useRef, useState, useLayoutEffect } from "react";
import { motion, useReducedMotion } from "framer-motion";
import {
  ArrowUp,
  ArrowUpRight,
  Lightbulb,
  FileText as FileIcon,
  Paperclip,
  Square,
  X,
  LockKeyhole,
  LockKeyholeOpen,
  PanelRight,
  Code2,
  Plus,
  ShieldCheck,
  KeyRound,
  RotateCcw,
  TriangleAlert,
} from "lucide-react";
import { Avatar } from "../../avatar/Avatar";
import { type Mood, moods, names, action } from "../../avatar/state";
import { api, hasContent, type Thread, type Draft, type FileText } from "./api";
import { type Session } from "./session";
import { Picker, label } from "../providers/Providers";
import type { Route } from "./api";
import { Markdown } from "./Markdown";

const prompts = [
  {
    icon: Lightbulb,
    name: "Brainstorm ideas",
    prompt: "Help me brainstorm a few creative ideas for ",
  },
  {
    icon: FileIcon,
    name: "Draft a message",
    prompt: "Write a friendly, concise message about ",
  },
  {
    icon: Code2,
    name: "Explain code",
    prompt: "Walk me through this code step by step.\n\n",
  },
];
function FileChip({ file, onClick }: { file: FileText; onClick?: () => void }) {
  return (
    <div className="file">
      <FileIcon />
      <span className="truncate">{file.name}</span>
      {onClick && (
        <button onClick={onClick} title="Remove attachment">
          <X />
        </button>
      )}
    </div>
  );
}
type Props = {
  thread: Thread;
  session: Session;
  saved: boolean;
  routes: Route[];
  selectModel: (model: string | null) => void;
  providers: () => void;
  privacy: () => void;
  preview: boolean;
  toggle: () => void;
  online: boolean;
  alert: (s: string) => void;
};
export function Chat({
  thread: t,
  session: s,
  saved,
  routes,
  selectModel,
  providers,
  privacy,
  preview,
  toggle,
  online,
  alert,
}: Props) {
  const input = useRef<HTMLTextAreaElement>(null);
  const log = useRef<HTMLDivElement>(null);
  const follow = useRef(true);

  const [demo, previewMood] = useState<Mood>();
  const reduced = useReducedMotion();
  const mood = demo ?? s.mood;
  const busy = !!s.current;
  const locked = t.private;
  const ready = hasContent(s.draft);
  const files = t.messages.flatMap((m) => (m.file ? [m.file] : []));
  const [opened, open] = useState<FileText>();
  useLayoutEffect(() => {
    const el = input.current!;
    el.style.height = "auto";
    el.style.height = Math.min(el.scrollHeight, 176) + "px";
  }, [s.draft.text]);
  useLayoutEffect(() => {
    if (follow.current && log.current)
      log.current.scrollTop = log.current.scrollHeight;
  }, [s.partial, t.messages.length, busy, s.error]);
  useEffect(() => {
    if (document.activeElement === document.body) input.current?.focus();
  }, [t.id]);
  function edit(draft: Draft) {
    s.edit(draft);
    input.current?.focus();
  }
  const connected = online || !!t.model?.startsWith("ollama/");
  function submit() {
    if (!ready || locked) return;
    if (!saved) {
      providers();
      return;
    }
    if (!connected) {
      alert("Offline. Your draft is still here.");
      return;
    }
    follow.current = true;
    if (s.error) void s.retry();
    else void s.submit();
  }
  const incoming = {
    initial: { opacity: 0, y: reduced ? 0 : 8 },
    animate: { opacity: 1, y: 0 },
    transition: {
      duration: reduced ? 0.1 : 0.2,
      ease: [0.22, 1, 0.36, 1] as const,
    },
  };
  const user = (d: Draft) => (
    <div className="user" dir="auto">
      {d.file && <FileChip file={d.file} />}
      {d.text}
    </div>
  );
  return (
    <div className="flex h-full min-w-0 flex-1">
      <div className="chat flex flex-1 flex-col min-w-0">
        <div className="chathead row">
          <Avatar mood={mood} size={34} />
          <strong>Nova</strong>
          <Picker
            routes={routes}
            selected={t.model ?? null}
            choose={selectModel}
            manage={providers}
            disabled={busy || s.queue.length > 0}
          />
          <div className="flex-1" />
          {import.meta.env.DEV && (
            <select
              aria-label="Preview avatar"
              value={demo ?? ""}
              onChange={(e) =>
                previewMood((e.target.value || undefined) as Mood | undefined)
              }
            >
              <option value="">Live</option>
              {moods.map((m) => (
                <option key={m} value={m}>
                  {names[m]}
                </option>
              ))}
            </select>
          )}
          <button
            className="privacy"
            role="switch"
            aria-checked={locked}
            title={
              busy
                ? "Stop the reply before changing privacy"
                : "No enabled provider is approved for private content"
            }
            disabled={busy || s.queue.length > 0}
            onClick={privacy}
          >
            {locked ? <LockKeyhole /> : <LockKeyholeOpen />}Private <span />
          </button>
          <button
            aria-label="Toggle preview"
            aria-pressed={preview}
            title="Thread preview"
            onClick={toggle}
          >
            <PanelRight />
          </button>
        </div>
        <div
          className="scroll log"
          ref={log}
          onScroll={(e) => {
            const a = e.currentTarget;
            follow.current = a.scrollHeight - a.clientHeight - a.scrollTop < 70;
          }}
        >
          <div className="measure">
            {!t.messages.length && !busy ? (
              <div className="welcome">
                <Avatar mood={mood} size={116} />
                <h1>Message Nova</h1>
                {locked ? (
                  <p>
                    Private threads stay paused until a private-safe provider is
                    available.
                  </p>
                ) : (
                  <div className="prompts">
                    {prompts.map(({ icon: Icon, name, prompt }) => (
                      <button
                        key={name}
                        onClick={() =>
                          edit({
                            ...s.draft,
                            text: s.draft.text
                              ? s.draft.text + "\n" + prompt
                              : prompt,
                          })
                        }
                      >
                        <Icon />
                        {name}
                        <ArrowUpRight className="ml-auto" />
                      </button>
                    ))}
                  </div>
                )}
              </div>
            ) : (
              <>
                {t.messages.map((m, i) => (
                  <div className="message" key={i}>
                    {m.notice && <div className="switchNotice">{m.notice}</div>}
                    {m.role === "user" ? (
                      user(m)
                    ) : (
                      <div className="reply">
                        <Avatar
                          size={28}
                          mood={i === t.messages.length - 1 ? mood : "idle"}
                          still={i !== t.messages.length - 1}
                        />
                        <div className="min-w-0">
                          <strong>Nova</strong>
                          <small className="ml-2">{label(m.model)}</small>
                          <time>
                            {new Date(m.at).toLocaleTimeString([], {
                              hour: "2-digit",
                              minute: "2-digit",
                            })}
                          </time>
                          <Markdown text={m.text} />
                        </div>
                      </div>
                    )}
                  </div>
                ))}
                {s.current && (
                  <motion.div {...incoming} className="message">
                    {user(s.current)}
                    <div className="reply mt-6">
                      <Avatar size={28} mood={mood} />
                      <div className="min-w-0">
                        <strong>Nova</strong>
                        {s.partial ? (
                          <Markdown text={s.partial} />
                        ) : (
                          <p>
                            {s.approval
                              ? "Waiting for approval"
                              : s.status || action[mood]}
                          </p>
                        )}
                      </div>
                    </div>
                  </motion.div>
                )}
              </>
            )}
          </div>
        </div>
        <div className="dock measure">
          {s.approval !== null && (
            <div className="approvalBox">
              <strong>Approve one paid Claude Sonnet 5.5 request?</strong>
              <p>
                Anthropic will receive this thread and attached text. API rates
                apply to the full input and up to 4,096 output tokens.
              </p>
              <div className="row">
                <button className="outlined" onClick={() => s.decide(false)}>
                  Deny
                </button>
                <button className="outlined" onClick={() => s.decide(true)}>
                  Approve once
                </button>
              </div>
            </div>
          )}
          {s.held && (
            <div className="notice row">
              <span>Unsent draft</span>
              <span className="truncate">
                {s.held.text || s.held.file?.name}
              </span>
              <button
                className="ml-auto"
                disabled={busy || locked || !!s.error}
                onClick={() => s.restore()}
              >
                Restore
              </button>
            </div>
          )}
          {s.queue.map((d, i) => (
            <div className="notice row" key={i}>
              <span className="muted">Queued</span>
              <span className="truncate">{d.text || d.file?.name}</span>
              {!busy && !s.error && i === 0 && (
                <button onClick={() => s.next()}>Resume</button>
              )}
              <button
                className="ml-auto"
                onClick={() => s.remove(i)}
                title="Remove queued message"
              >
                <X />
              </button>
            </div>
          ))}
          {s.error && (
            <div className="notice row" role="alert">
              <TriangleAlert />
              {s.error}
              <button
                className="ml-auto"
                disabled={!connected || locked || !ready}
                onClick={s.error.includes("Providers") ? providers : submit}
              >
                <RotateCcw />
                {s.error.includes("Providers") ? "Providers" : "Retry"}
              </button>
              <button aria-label="Dismiss" onClick={() => s.dismiss()}>
                <X />
              </button>
            </div>
          )}
          {locked ? (
            <div className="notice row">
              <ShieldCheck />
              Paused: no private-safe provider
            </div>
          ) : (
            !saved && (
              <button className="setup" onClick={providers}>
                <KeyRound />
                Connect a provider to start chatting <ArrowUpRight />
              </button>
            )
          )}
          <div className="composer">
            {s.draft.file && (
              <FileChip
                file={s.draft.file}
                onClick={() => edit({ ...s.draft, file: null })}
              />
            )}
            <textarea
              ref={input}
              aria-label="Message Nova"
              placeholder={
                locked
                  ? "Private thread paused"
                  : busy
                    ? "Queue a message…"
                    : "Message Nova…"
              }
              dir="auto"
              disabled={locked}
              rows={1}
              maxLength={64000}
              value={s.draft.text}
              onChange={(e) => s.edit({ ...s.draft, text: e.target.value })}
              onKeyDown={(e) => {
                if (
                  e.key === "Enter" &&
                  !e.shiftKey &&
                  !e.nativeEvent.isComposing
                ) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
            <div className="row controls">
              <button
                title="Attach a text file"
                aria-label="Attach a text file"
                disabled={locked}
                onClick={async () => {
                  try {
                    const file = await api.file();
                    if (file) edit({ ...s.draft, file });
                  } catch (e) {
                    alert(String(e));
                  }
                }}
              >
                <Paperclip />
              </button>
              <span className="flex-1" />
              {busy && (
                <button
                  aria-label="Stop reply"
                  title="Stop reply"
                  onClick={() => s.stop()}
                >
                  <Square fill="currentColor" />
                </button>
              )}
              {(!busy || ready) && (
                <button
                  title={busy ? "Queue message" : "Send message"}
                  aria-label={busy ? "Queue message" : "Send message"}
                  className="send"
                  disabled={locked || !ready || s.stopping}
                  onClick={submit}
                >
                  {busy ? <Plus /> : <ArrowUp />}
                </button>
              )}
            </div>
          </div>
        </div>
      </div>
      {preview && (
        <motion.aside
          initial={{ width: reduced ? 360 : 0, opacity: 0 }}
          animate={{ width: 360, opacity: 1 }}
          transition={
            reduced
              ? { duration: 0.1 }
              : { type: "spring", stiffness: 320, damping: 32 }
          }
          className="preview scroll"
        >
          <div className="between">
            <strong>Preview</strong>
            <button aria-label="Close preview" onClick={toggle}>
              <X />
            </button>
          </div>
          <h2>{t.title}</h2>
          <p>
            {t.messages.length} messages · {locked ? "Private" : "Public"}
          </p>
          <h3>Attachments</h3>
          {files.length === 0 && !s.draft.file && (
            <p>Text files you attach will appear here.</p>
          )}
          {[...files, ...(s.draft.file ? [s.draft.file] : [])].map((f, i) => (
            <button className="w-full" key={i} onClick={() => open(f)}>
              <FileChip file={f} />
            </button>
          ))}
          {opened && <pre>{opened.text}</pre>}
        </motion.aside>
      )}
    </div>
  );
}

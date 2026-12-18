import { moodFor } from "../../avatar/state";
import { api, blank, hasContent, type Draft } from "./api";

export class Session {
  draft = blank;
  held: Draft | null = null;
  queue: Draft[] = [];
  current: Draft | null = null;
  partial = "";
  error = "";
  status = "";
  approval: number | null = null;
  detail = "";
  working = false;
  waiting = "";
  done = false;
  stopping = false;
  private revision = 0;
  private notify: () => void;
  private refresh: () => Promise<void>;
  readonly id: number;
  constructor(id: number, notify: () => void, refresh: () => Promise<void>) {
    this.id = id;
    this.notify = notify;
    this.refresh = refresh;
  }
  get mood() {
    return moodFor({
      rate_limited: this.error.startsWith("Rate limited"),
      error: !!this.error && !this.error.startsWith("Stopped"),
      approval: this.approval !== null,
      working: this.working,
      thinking: !!this.current,
      done: this.done,
    });
  }
  edit(draft: Draft) {
    this.draft = draft;
    this.notify();
  }
  dismiss() {
    this.error = "";
    this.notify();
  }
  async submit() {
    if (!hasContent(this.draft) || this.stopping) return;
    this.queue.push(this.draft);
    this.draft = blank;
    this.error = "";
    this.notify();
    if (!this.current) await this.next();
  }
  async next() {
    if (this.current || !this.queue.length) return;
    const version = ++this.revision;
    const d = this.queue.shift()!;
    this.current = d;
    this.partial = "";
    this.error = "";
    this.detail = "";
    this.waiting = "";
    this.working = false;
    this.done = false;
    this.notify();
    try {
      this.status = "";
      this.approval = null;
      await api.send(
        this.id,
        d,
        (s) => {
          if (this.current === d) {
            this.partial += s;
            this.notify();
          }
        },
        (e) => {
          if (this.current !== d) return;
          if (e.kind === "clear") {
            this.partial = "";
            this.approval = null;
          }
          if (e.kind === "status") this.status = e.text;
          if (e.kind === "approval") {
            this.detail = "";
            this.approval = e.run;
          }
          if (e.kind === "permission") {
            this.detail = e.detail;
            this.approval = e.run;
          }
          if (e.kind === "waiting") this.waiting = e.text;
          if (e.kind === "working") {
            this.working = true;
            this.status = e.text;
          }
          this.notify();
        },
      );
      this.approval = null;
    } catch (e) {
      this.approval = null;
      this.error = String(e);
      if (hasContent(this.draft)) this.held = this.draft;
      this.draft = d;
      this.working = false;
      this.waiting = "";
      this.current = null;
      this.partial = "";
      this.stopping = false;
      this.notify();
      // A failed attempt can change provider availability and the next auto pick.
      await this.refresh().catch(() => {});
      return;
    }
    try {
      await this.refresh();
    } catch {
      this.error = "Saved locally. Reopen FreeBot to reload this reply.";
    }
    this.working = false;
    this.waiting = "";
    this.current = null;
    this.partial = "";
    this.done = true;
    const paused = this.stopping;
    this.stopping = false;
    this.notify();
    setTimeout(() => {
      if (this.revision === version) {
        this.done = false;
        this.notify();
      }
    }, 350);
    if (!paused && !this.error) await this.next();
  }
  async decide(allow: boolean) {
    if (this.approval === null) return;
    const id = this.approval;
    this.approval = null;
    this.notify();
    try {
      await api.decide(id, allow);
    } catch (e) {
      this.error = String(e);
      this.notify();
    }
  }
  async stop() {
    this.stopping = true;
    this.notify();
    try {
      await api.stop(this.id);
    } catch (e) {
      this.error = String(e);
      this.stopping = false;
      this.notify();
    }
  }
  retry() {
    if (!hasContent(this.draft)) return this.next();
    this.queue.unshift(this.draft);
    this.draft = blank;
    return this.next();
  }
  remove(i: number) {
    this.queue.splice(i, 1);
    this.notify();
  }
  restore() {
    if (this.held) {
      const previous = this.draft;
      this.draft = this.held;
      this.held = hasContent(previous) ? previous : null;
      this.notify();
    }
  }
}

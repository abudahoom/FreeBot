import { useEffect, useState } from "react";
import { ImagePlus, LoaderCircle, RotateCcw, Square, X } from "lucide-react";
import { media, providers, type Item, type Provider } from "./api";
import { Detail, ImagePreview } from "./Library";
import "./media.css";

export function useThreadImages(thread: number) {
  const [items, set] = useState<Item[]>([]);
  useEffect(() => {
    let current = true;
    void media<Item[]>({
      kind: "list",
      thread,
      query: "",
      filter: "image",
      offset: 0,
    })
      .then((v) => {
        if (current) set(v ?? []);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [thread]);
  const reload = () =>
    media<Item[]>({
      kind: "list",
      thread,
      query: "",
      filter: "image",
      offset: 0,
    }).then((v) => set(v ?? []));
  return { items: [...items].reverse(), reload };
}
export function ThreadImages({
  items,
  regenerate,
}: {
  items: Item[];
  regenerate: (p: string) => void;
}) {
  const [selected, open] = useState<Item>();
  return (
    <>
      {items.map((item) => (
        <article key={item.id} className="threadImage">
          <div className="user">{item.prompt}</div>
          <div className="threadImageCard">
            <button
              aria-label="Open generated image"
              onClick={() => open(item)}
            >
              <ImagePreview item={item} />
            </button>
            <div className="between">
              <span>
                {item.source}
                {item.private ? " · Private" : ""}
              </span>
              <button
                aria-label="Regenerate image"
                title="Use this description again"
                onClick={() => regenerate(item.prompt)}
              >
                <RotateCcw />
              </button>
            </div>
          </div>
        </article>
      ))}
      {selected && <Detail item={selected} close={() => open(undefined)} />}
    </>
  );
}
export function ImageComposer({
  thread,
  privateThread,
  initial,
  onDone,
  close,
  openSettings,
}: {
  thread: number;
  privateThread: boolean;
  initial: string;
  onDone: () => Promise<unknown>;
  close: () => void;
  openSettings: () => void;
}) {
  const [text, write] = useState(initial),
    [mode, pick] = useState<Provider>(privateThread ? "comfy" : "cloudflare"),
    [busy, wait] = useState(false),
    [error, fail] = useState("");
  async function generate() {
    if (busy || !text.trim()) return;
    wait(true);
    fail("");
    try {
      await media({
        kind: "generate",
        thread,
        provider: privateThread ? "comfy" : mode,
        prompt: text,
      });
      write("");
      await onDone();
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }
  return (
    <form
      className="composer imageComposer"
      onSubmit={(e) => {
        e.preventDefault();
        void generate();
      }}
    >
      <header className="between">
        <strong>
          <ImagePlus /> Image generation
        </strong>
        <button
          type="button"
          disabled={busy}
          aria-label="Close image mode"
          onClick={close}
        >
          <X />
        </button>
      </header>
      <textarea
        autoFocus
        rows={2}
        value={text}
        onChange={(e) => write(e.target.value)}
        placeholder="Describe the image you want…"
        aria-label="Image description"
        maxLength={2048}
        disabled={busy}
      />
      <div className="row imageControls">
        <select
          aria-label="Image provider"
          value={privateThread ? "comfy" : mode}
          onChange={(e) => pick(e.target.value as Provider)}
          disabled={busy || privateThread}
        >
          {Object.entries(providers)
            .filter(([id]) => !privateThread || id === "comfy")
            .map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
        </select>
        <button type="button" disabled={busy} onClick={openSettings}>
          Image settings
        </button>
        <span className="flex-1" />
        {busy ? (
          <button
            type="button"
            className="outlined"
            onClick={() =>
              void media({ kind: "stop", thread }).catch((e) => fail(String(e)))
            }
          >
            <Square />
            Stop waiting
          </button>
        ) : (
          <button className="primary" disabled={!text.trim()}>
            <ImagePlus />
            Generate
          </button>
        )}
      </div>
      {busy && (
        <div className="imageBusy" role="status">
          <LoaderCircle />
          Waiting for the image…
        </div>
      )}
      {error && (
        <p className="mediaError" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}

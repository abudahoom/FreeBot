import { useEffect, useRef, useState } from "react";
import {
  ArrowUpRight,
  Download,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  LayoutGrid,
  List,
  LockKeyhole,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { date, media, type Body, type Item } from "./api";
import { Markdown } from "../threads/Markdown";
import "./media.css";

export function ImagePreview({ item }: { item: Item }) {
  const [url, set] = useState(""),
    [failed, fail] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let mounted = true,
      started = false;
    function load() {
      if (started) return;
      started = true;
      void media<Body>({ kind: "read", id: item.id })
        .then((v) => {
          if (mounted) set(v?.url ?? "");
        })
        .catch(() => {
          if (mounted) fail(true);
        });
    }
    if (!anchor.current || typeof IntersectionObserver === "undefined") {
      load();
      return () => {
        mounted = false;
      };
    }
    const observer = new IntersectionObserver(
      (items) => {
        if (items.some((i) => i.isIntersecting)) {
          load();
          observer.disconnect();
        }
      },
      { rootMargin: "120px" },
    );
    observer.observe(anchor.current);
    return () => {
      mounted = false;
      observer.disconnect();
    };
  }, [item.id]);
  return (
    <div className="mediaPreview" ref={anchor}>
      {url ? (
        <img src={url} alt={item.prompt || item.title} loading="lazy" />
      ) : (
        <div className="mediaPlaceholder">
          <ImageIcon />
          {failed && <span>Image unavailable</span>}
        </div>
      )}
    </div>
  );
}
export function Detail({
  item,
  close,
  remove,
  openThread,
  openReport,
}: {
  item: Item;
  close: () => void;
  remove?: () => void;
  openThread?: (id: number) => void;
  openReport?: () => void;
}) {
  const [data, set] = useState<Body>(),
    [error, fail] = useState(""),
    [busy, wait] = useState(false);
  useEffect(() => {
    let current = true;
    void media<Body>({ kind: "read", id: item.id })
      .then((v) => {
        if (current) set(v);
      })
      .catch((e) => {
        if (current) fail(String(e));
      });
    return () => {
      current = false;
    };
  }, [item.id]);
  async function action(work: () => Promise<unknown>) {
    wait(true);
    fail("");
    try {
      await work();
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }
  return (
    <div
      className="scrim"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <section
        className="popup mediaDetail"
        role="dialog"
        aria-label={item.title}
      >
        <header className="between">
          <div>
            <div className="mediaEyebrow">
              {item.kind} {item.private && "· Private"}
            </div>
            <h2>{item.title}</h2>
          </div>
          <button aria-label="Close preview" onClick={close}>
            <X />
          </button>
        </header>
        <p className="muted">
          {item.source} · {date(item.created)}
        </p>
        {data?.url && (
          <img
            className="mediaFull"
            src={data.url}
            alt={item.prompt || item.title}
          />
        )}
        {data?.text && <Markdown text={data.text} />}
        {!data && !error && <p>Loading…</p>}
        {error && (
          <p className="mediaError" role="alert">
            {error}
          </p>
        )}
        <footer className="row">
          {item.thread && openThread && (
            <button
              className="outlined"
              onClick={() => openThread(item.thread!)}
            >
              <ArrowUpRight />
              Open source thread
            </button>
          )}
          {item.run && openReport && (
            <button className="outlined" onClick={openReport}>
              <ArrowUpRight />
              Run history
            </button>
          )}
          <button
            className="outlined"
            disabled={busy}
            onClick={() =>
              action(() => media({ kind: "save", id: item.id, reveal: false }))
            }
          >
            <Download />
            Save copy
          </button>
          <button
            className="outlined"
            disabled={busy}
            onClick={() =>
              action(() => media({ kind: "save", id: item.id, reveal: true }))
            }
          >
            <FolderOpen />
            Save and reveal
          </button>
          {remove && (
            <button
              className="danger"
              disabled={busy}
              onClick={() =>
                action(async () => {
                  await media({ kind: "remove", id: item.id });
                  remove();
                })
              }
            >
              <Trash2 />
              Remove
            </button>
          )}
        </footer>
      </section>
    </div>
  );
}
export function Library({
  open,
  report,
}: {
  open: (id: number) => void;
  report: () => void;
}) {
  const [mode, layout] = useState<"grid" | "mosaic" | "list">("grid"),
    [query, search] = useState(""),
    [type, filter] = useState(""),
    [offset, page] = useState(0);
  const [items, set] = useState<Item[]>([]),
    [detail, inspect] = useState<Item>(),
    [error, fail] = useState(""),
    [loading, wait] = useState(true),
    [revision, refresh] = useState(0);
  useEffect(() => {
    let current = true;
    const handler = setTimeout(
      () =>
        void media<Item[]>({ kind: "list", query, filter: type, offset })
          .then((v) => {
            if (current) {
              set(v ?? []);
              wait(false);
            }
          })
          .catch((e) => {
            if (current) {
              fail(String(e));
              wait(false);
            }
          }),
      140,
    );
    return () => {
      clearTimeout(handler);
      current = false;
    };
  }, [type, query, offset, revision]);
  function reset() {
    page(0);
    wait(true);
    fail("");
  }
  return (
    <section className="mediaPage">
      <header className="between mediaPageHead">
        <div>
          <div className="mediaEyebrow">Workspace</div>
          <h1>Library</h1>
          <p>Images, project documents, and automation reports on this PC.</p>
        </div>
      </header>
      <div className="mediaToolbar">
        <label className="mediaSearch">
          <Search />
          <input
            aria-label="Search Library"
            placeholder="Search by title or prompt"
            value={query}
            onChange={(e) => {
              search(e.target.value);
              reset();
            }}
          />
        </label>
        <div className="mediaFilters">
          {[
            ["", "All"],
            ["image", "Images"],
            ["document", "Documents"],
            ["report", "Reports"],
          ].map(([v, label]) => (
            <button
              key={v}
              aria-pressed={type === v}
              onClick={() => {
                filter(v);
                reset();
              }}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="row mediaLayouts">
          <button
            aria-label="Grid view"
            aria-pressed={mode === "grid"}
            onClick={() => layout("grid")}
          >
            <LayoutGrid />
          </button>
          <button
            aria-label="Mosaic view"
            aria-pressed={mode === "mosaic"}
            onClick={() => layout("mosaic")}
          >
            <ImageIcon />
          </button>
          <button
            aria-label="List view"
            aria-pressed={mode === "list"}
            onClick={() => layout("list")}
          >
            <List />
          </button>
        </div>
      </div>
      {error ? (
        <p role="alert" className="mediaError">
          {error}
        </p>
      ) : loading ? (
        <div className="mediaEmpty">Loading Library…</div>
      ) : !items.length ? (
        <div className="mediaEmpty">
          <FolderOpen />
          <h2>
            {query || type ? "No matching items" : "Your Library is empty"}
          </h2>
          <p>
            Generate an image, write a project document, or run an automation
            report.
          </p>
        </div>
      ) : (
        <div className={"libraryItems " + mode}>
          {items.map((item) => (
            <button
              key={item.id}
              className="libraryItem"
              onClick={() => inspect(item)}
            >
              {item.kind === "image" && mode !== "list" ? (
                <ImagePreview item={item} />
              ) : (
                <span className="libraryDocument">
                  {item.kind === "image" ? <ImageIcon /> : <FileText />}
                </span>
              )}
              <span className="libraryName">
                <strong>{item.title}</strong>
                <small>
                  {item.kind} · {item.source}
                </small>
              </span>
              {item.private && (
                <span className="libraryPrivate" title="Private">
                  <LockKeyhole />
                </span>
              )}
            </button>
          ))}
        </div>
      )}
      {(offset > 0 || items.length === 60) && (
        <footer className="row mediaPager">
          <button
            className="outlined"
            disabled={!offset}
            onClick={() => {
              page(Math.max(0, offset - 60));
              wait(true);
            }}
          >
            Previous
          </button>
          <button
            className="outlined"
            disabled={items.length < 60}
            onClick={() => {
              page(offset + 60);
              wait(true);
            }}
          >
            Next
          </button>
        </footer>
      )}
      {detail && (
        <Detail
          item={detail}
          close={() => inspect(undefined)}
          remove={() => {
            inspect(undefined);
            refresh(revision + 1);
          }}
          openThread={open}
          openReport={report}
        />
      )}
    </section>
  );
}

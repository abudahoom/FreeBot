import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import {
  Pause,
  Play,
  RotateCcw,
  ChevronLeft,
  ChevronRight,
  Orbit,
} from "lucide-react";
import { Avatar } from "./Avatar";
import { moods, names } from "./state";
import "./preview.css";

const detail = {
  idle: "Breathes, blinks, and follows your cursor.",
  thinking: "Nods, then looks up and to the right.",
  working: "Bounces and squashes on landing.",
  approval: "Waits for your decision with an amber pulse.",
  done: "Squashes, springs back, then returns to idle.",
  error: "Shakes three times, then droops.",
  rate_limited: "Loses color, closes its eyes, and breathes slowly.",
};
function Preview() {
  const [index, select] = useState(0);
  const [iteration, replay] = useState(0);
  const [play, setPlay] = useState(false);
  const [small, smallMode] = useState(false);
  const [reduced, reduce] = useState(false);
  const [settled, settle] = useState(false);
  const [visible, show] = useState(!document.hidden);
  const m = moods[index];
  function choose(i: number) {
    select((i + moods.length) % moods.length);
    replay((n) => n + 1);
    settle(false);
    setPlay(false);
  }
  useEffect(() => {
    const changed = () => show(!document.hidden);
    function key(e: KeyboardEvent) {
      if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        choose(index + (e.key === "ArrowRight" ? 1 : -1));
      } else if (/^[1-7]$/.test(e.key)) choose(Number(e.key) - 1);
    }
    document.addEventListener("visibilitychange", changed);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("keydown", key);
      document.removeEventListener("visibilitychange", changed);
    };
  }, [index]);
  useEffect(() => {
    if (!visible) return;
    const timer = play
      ? window.setTimeout(() => {
          if (index === 6) setPlay(false);
          else {
            settle(false);
            select((i) => i + 1);
          }
        }, [6100, 3950, 3100, 3750, 1750, 2700, 6200][index])
      : undefined;
    return () => window.clearTimeout(timer);
  }, [play, index, visible]);
  useEffect(() => {
    if (
      m !== "done" ||
      reduced ||
      matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      return;
    const t = window.setTimeout(() => settle(true), 375);
    return () => window.clearTimeout(t);
  }, [m, iteration, reduced]);
  return (
    <main>
      <header>
        <strong>
          <Orbit size={23} color="#b5a1ff" />
          FreeBot
        </strong>
        <i />
        Avatar preview
        <button
          className="play"
          onClick={() => {
            if (!play) {
              choose(0);
              setPlay(true);
            } else setPlay(false);
          }}
        >
          {play ? <Pause /> : <Play />}
          {play ? "Pause" : "Play all"}
        </button>
      </header>
      <section>
        <nav>
          <div className="seg">
            {["Preview", "Chat size"].map((l, i) => (
              <button
                key={l}
                aria-pressed={small == !!i}
                onClick={() => smallMode(!!i)}
              >
                {l}
              </button>
            ))}
          </div>
          <button
            role="switch"
            aria-checked={reduced}
            onClick={() => reduce(!reduced)}
          >
            Reduce motion <b />
          </button>
        </nav>
        <div className="stage">
          <button aria-label="Previous state" onClick={() => choose(index - 1)}>
            <ChevronLeft />
          </button>
          <div className="subject">
            <Avatar
              key={index + "-" + iteration}
              size={small ? 36 : 190}
              reduced={reduced}
              mood={settled ? "idle" : m}
            />
            <div className="shadow" style={{ width: small ? 32 : 130 }} />
          </div>
          <button aria-label="Next state" onClick={() => choose(index + 1)}>
            <ChevronRight />
          </button>
        </div>
        <article>
          <h1>
            {names[m]}
            <button
              title="Replay state"
              aria-label="Replay state"
              onClick={() => choose(index)}
            >
              <RotateCcw />
            </button>
          </h1>
          <p>{reduced ? "Static status with motion reduced." : detail[m]}</p>
        </article>
      </section>
      <footer>
        {moods.map((m, i) => (
          <button key={m} onClick={() => choose(i)} aria-pressed={i === index}>
            <Avatar size={44} mood={m} still />
            <span>{names[m]}</span>
          </button>
        ))}
      </footer>
    </main>
  );
}
const hero = location.search === "?hero";
if (hero) document.body.style.background = "transparent";
createRoot(document.getElementById("root")!).render(
  hero ? (
    <div style={{ display: "grid", height: "100dvh", placeItems: "center" }}>
      <Avatar size={144} mood="idle" />
    </div>
  ) : (
    <Preview />
  ),
);

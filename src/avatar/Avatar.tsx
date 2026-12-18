import { useId, useEffect, useRef, useState, type CSSProperties } from "react";
import { Check, Clock3, Hand, Lightbulb, Loader, Minus, X } from "lucide-react";
import { type Mood, action } from "./state";
import "./avatar.css";

const shape =
  "M50 12 Q66 11 78 24 Q90 37 91 55 Q93 72 81 81 Q70 90 50 89 Q30 91 18 81 Q7 71 9 55 Q10 38 22 25 Q34 12 50 12Z";
const tilted =
  "M50 10 Q68 8 78 21 Q87 33 89 51 Q93 71 80 80 Q66 90 50 88 Q27 89 19 79 Q10 70 10 54 Q10 40 23 27 Q34 15 50 10Z";
const icons = {
  idle: Minus,
  thinking: Lightbulb,
  working: Loader,
  approval: Hand,
  done: Check,
  error: X,
  rate_limited: Clock3,
};

export function Avatar({
  mood,
  size = 36,
  still = false,
  reduced = false,
}: {
  mood: Mood;
  size?: number;
  still?: boolean;
  reduced?: boolean;
}) {
  const id = "blob" + useId().replace(/[^a-zA-Z0-9]/g, "");
  const ref = useRef<HTMLDivElement>(null);
  const [live, setLive] = useState(false);
  const [soft, setSoft] = useState(
    () => window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  const quiet = soft || reduced;
  const moving = live && !quiet && !still;
  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const updateMotion = () => setSoft(media.matches);
    let seen = false;
    const update = () => setLive(seen && !document.hidden);
    const observer = new IntersectionObserver(([entry]) => {
      seen = entry.isIntersecting;
      update();
    });
    observer.observe(ref.current!);
    document.addEventListener("visibilitychange", update);
    media.addEventListener("change", updateMotion);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", update);
      media.removeEventListener("change", updateMotion);
    };
  }, []);
  useEffect(() => {
    const el = ref.current!;
    if (!moving || mood !== "idle") return;
    let timer: number;
    function schedule() {
      timer = window.setTimeout(
        () => {
          el.classList.add("blinking");
          timer = window.setTimeout(() => {
            el.classList.remove("blinking");
            schedule();
          }, 120);
        },
        3000 + Math.random() * 3000,
      );
    }
    schedule();
    const track = (e: PointerEvent) => {
      const r = el.getBoundingClientRect(),
        x = e.clientX - r.x - r.width / 2,
        y = e.clientY - r.y - r.height / 2;
      const norm = Math.max(85, Math.hypot(x, y));
      const dist = Math.min(3, size * 0.044);
      el.style.setProperty("--lookX", (x * dist) / norm + "px");
      el.style.setProperty("--lookY", (y * dist) / norm + "px");
    };
    window.addEventListener("pointermove", track);
    return () => {
      window.clearTimeout(timer);
      el.classList.remove("blinking");
      window.removeEventListener("pointermove", track);
    };
  }, [mood, moving, size]);
  const Icon = icons[mood];
  const fill = (type: string) => "url(#" + id + type + ")";
  const detailed = size >= 72;
  return (
    <div
      ref={ref}
      title={action[mood]}
      role="img"
      aria-label={action[mood]}
      data-mood={mood}
      data-live={moving}
      data-static={quiet || still}
      className="avatar"
      style={
        {
          width: size,
          height: size,
          "--eyeShift": Math.min(size * 0.04, 5) + "px",
          "--fuzz": Math.min(2, size * 0.023) + "px",
        } as CSSProperties
      }
    >
      {mood === "approval" && <span className="approval-ring" />}
      <div className="blob-motion" key={mood}>
        <svg
          viewBox="0 0 100 100"
          width={size}
          height={size}
          aria-hidden="true"
        >
          <defs>
            <radialGradient id={id + "color"} cx=".35" cy=".2" r=".84">
              <stop stopColor="#e1cdff" />
              <stop offset=".29" stopColor="#ba9afa" />
              <stop offset=".64" stopColor="#9171f1" />
              <stop offset=".88" stopColor="#7854dc" />
              <stop offset="1" stopColor="#5537a5" />
            </radialGradient>
            <linearGradient id={id + "star"} x2=".4" y2="1">
              <stop stopColor="#fff4c1" />
              <stop offset=".58" stopColor="#ffda70" />
              <stop offset="1" stopColor="#ff9e43" />
            </linearGradient>
            <linearGradient id={id + "eye"} x2=".2" y2="1">
              <stop stopColor="#2e1c52" />
              <stop offset=".62" stopColor="#160f2e" />
              <stop offset="1" stopColor="#382363" />
            </linearGradient>
            {detailed && (
              <>
                <filter
                  id={id + "texture"}
                  x="-12%"
                  y="-12%"
                  width="124%"
                  height="124%"
                  colorInterpolationFilters="sRGB"
                >
                  <feTurbulence
                    type="fractalNoise"
                    baseFrequency=".85"
                    numOctaves="3"
                    seed="14"
                    result="noise"
                  />
                  <feDisplacementMap
                    in="SourceGraphic"
                    in2="noise"
                    scale="6"
                    xChannelSelector="R"
                    yChannelSelector="G"
                  />
                </filter>
                <filter id={id + "grain"}>
                  <feTurbulence
                    baseFrequency="1.28"
                    numOctaves="3"
                    seed="2"
                    stitchTiles="stitch"
                  />
                  <feColorMatrix type="saturate" values="0" />
                  <feComposite in2="SourceGraphic" operator="in" />
                </filter>
              </>
            )}
            <path id={id + "body"} d={shape}>
              {moving && mood === "thinking" && (
                <animate
                  attributeName="d"
                  values={[shape, tilted, shape].join(";")}
                  dur="1.8s"
                  begin="0.18s"
                  repeatCount="indefinite"
                  calcMode="spline"
                  keyTimes="0;.5;1"
                  keySplines=".42 0 .58 1;.42 0 .58 1"
                />
              )}
            </path>
          </defs>
          <use
            href={"#" + id + "body"}
            className="blob-fuzz"
            fill={fill("color")}
            stroke={fill("color")}
            strokeWidth="2.8"
          />
          <g filter={detailed ? fill("texture") : undefined}>
            <use href={"#" + id + "body"} fill={fill("color")} />
            {detailed && (
              <use
                href={"#" + id + "body"}
                filter={fill("grain")}
                opacity=".35"
                style={{ mixBlendMode: "soft-light" }}
              />
            )}
          </g>
          <g className="face">
            {[37, 63].map((cx, i) => (
              <g key={cx} transform={"translate(" + cx + " 54)"}>
                <ellipse
                  cx={i ? 7 : -7}
                  cy="10"
                  rx="6.8"
                  ry="3.6"
                  fill="#ff9bc7"
                  opacity=".65"
                  style={{ filter: "blur(2px)" }}
                />
                <g className="eye">
                  {mood === "rate_limited" ? (
                    <path
                      d="M-5 1H5"
                      stroke="#211735"
                      strokeWidth="3.5"
                      strokeLinecap="round"
                    />
                  ) : mood === "done" ? (
                    <path
                      d="M-5 2Q0 -8 5 2"
                      fill="none"
                      stroke="#211735"
                      strokeWidth="3.7"
                      strokeLinecap="round"
                    />
                  ) : (
                    <g
                      transform={
                        mood === "error"
                          ? "rotate(" + (i ? 22 : -22) + ") scale(1 .76)"
                          : undefined
                      }
                    >
                      <ellipse
                        rx={mood === "approval" ? 6 : 5.35}
                        ry={mood === "approval" ? 9.6 : 8}
                        fill={fill("eye")}
                      />
                      <ellipse
                        cx="-1.6"
                        cy="-3.35"
                        rx="1.8"
                        ry="2.15"
                        fill="white"
                        opacity=".95"
                      />
                      <circle
                        cx="1.9"
                        cy="3.5"
                        r="1"
                        fill="#d4bbff"
                        opacity=".65"
                      />
                    </g>
                  )}
                </g>
              </g>
            ))}
          </g>
          <g transform="translate(76 23) rotate(16)">
            <path
              d="M0 -11 Q1 -12 2 -8 Q3 -3 9 -2 Q13 0 9 1 Q3 3 2 8 Q0 14 -2 8 Q-3 3 -9 1 Q-13 0 -9 -2 Q-3 -3 -2 -8 Q-1 -12 0 -11"
              fill={fill("star")}
              stroke="#ffebac"
              strokeWidth=".65"
              style={{ filter: "drop-shadow(0 1px 1px #50259166)" }}
            />
          </g>
        </svg>
      </div>
      {(quiet || still) && mood !== "idle" && (
        <span className="mood-icon">
          <Icon size="66%" strokeWidth={2.4} />
        </span>
      )}
    </div>
  );
}

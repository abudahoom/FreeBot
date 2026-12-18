import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter/index.css";
import { MotionConfig } from "framer-motion";
import { App } from "./App";
import "./styles.css";
createRoot(document.getElementById("root")!).render(
  <MotionConfig reducedMotion="user">
    <App />
  </MotionConfig>,
);

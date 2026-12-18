import { build } from "esbuild";
import { readFileSync, writeFileSync } from "node:fs";
const files = (
  await build({
    entryPoints: ["src/avatar/Preview.tsx"],
    bundle: true,
    minify: true,
    outdir: "out",
    write: false,
    define: { "process.env.NODE_ENV": '"production"' },
  })
).outputFiles;
const font = readFileSync(
  "node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2",
).toString("base64");
const page =
  '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>FreeBot • Avatar preview</title><style>@font-face{font-family:Inter;font-weight:100 900;src:url(data:font/woff2;base64,' +
  font +
  ")}" +
  files.find((f) => f.path.endsWith(".css")).text +
  '</style><div id="root"></div><script>' +
  files
    .find((f) => f.path.endsWith(".js"))
    .text.replaceAll("</script", "<\\/script") +
  "</script></html>";
writeFileSync(process.argv[2] || "FreeBot-Avatar.html", page);

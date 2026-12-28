import { cp, mkdir } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as esbuild from "esbuild";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const publicDir = join(root, "public");

await mkdir(publicDir, { recursive: true });
await esbuild.build({
  entryPoints: [join(root, "src/client/app.ts")],
  bundle: true,
  outfile: join(publicDir, "app.js"),
  format: "esm",
  target: "es2022",
  sourcemap: true,
});
await cp(join(root, "src/client/index.html"), join(publicDir, "index.html"));
await cp(join(root, "src/client/styles.css"), join(publicDir, "styles.css"));

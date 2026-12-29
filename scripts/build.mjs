import { cp, mkdir, rm } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as esbuild from "esbuild";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const publicDir = join(root, "public");
const clientDir = join(root, "src/client");

await rm(publicDir, { recursive: true, force: true });
await mkdir(publicDir, { recursive: true });
await esbuild.build({
  entryPoints: [join(clientDir, "app.js")],
  bundle: true,
  outfile: join(publicDir, "app.js"),
  format: "esm",
  target: "es2022",
  sourcemap: true,
});
await cp(join(clientDir, "index.html"), join(publicDir, "index.html"));
await cp(join(clientDir, "styles.css"), join(publicDir, "styles.css"));
await cp(join(clientDir, "favicon.svg"), join(publicDir, "favicon.svg"));
await cp(join(clientDir, "art"), join(publicDir, "art"), { recursive: true });

import { mkdirSync, readFileSync, writeFileSync, existsSync, symlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
const out = join(here, "dist");
mkdirSync(out, { recursive: true });
const modules = join(here, "node_modules");
if (!existsSync(modules)) {
  try {
    symlinkSync(join(root, "web", "node_modules"), modules, "junction");
  } catch {
    try {
      symlinkSync(join(root, "web", "node_modules"), modules, "dir");
    } catch {}
  }
}

function run(args, cwd) {
  const result = Bun.spawnSync(args, { cwd, stdout: "pipe", stderr: "pipe" });
  if (result.exitCode !== 0) {
    throw new Error(result.stderr.toString() || result.stdout.toString());
  }
  return result.stdout.toString();
}

const web = join(root, "web");
run(["bun", "build", "../viewer/src/worker.ts", "--outfile", "../viewer/dist/worker.js", "--format", "iife", "--minify"], web);
run(
  [
    "bun",
    "build",
    "../viewer/src/main.tsx",
    "--outfile",
    "../viewer/dist/main.js",
    "--format",
    "iife",
    "--minify",
    "--target",
    "browser",
  ],
  web,
);
run(["bun", "build", "../viewer/src/viewer.css", "--outfile", "../viewer/dist/viewer.css", "--minify"], web);

let css = readFileSync(join(out, "viewer.css"), "utf8");
for (const [name, file] of [
  ["schibsted.woff2", join(root, "web/src/fonts/schibsted.woff2")],
  ["martian.woff2", join(root, "web/src/fonts/martian.woff2")],
]) {
  if (!existsSync(file)) throw new Error(`Missing font ${file}`);
  const data = `data:font/woff2;base64,${readFileSync(file).toString("base64")}`;
  css = css.replaceAll(`url(../../web/src/fonts/${name})`, `url(${data})`);
  css = css.replaceAll(`url("../../web/src/fonts/${name}")`, `url(${data})`);
  if (css.includes(name)) throw new Error(`Font ${name} was not inlined`);
}
const worker = readFileSync(join(out, "worker.js"), "utf8").replaceAll("</script", "<\\/script");
const main = readFileSync(join(out, "main.js"), "utf8").replaceAll("</script", "<\\/script");
const brand = name => readFileSync(join(root, "brand", name), "utf8");
const html = readFileSync(join(here, "index.html"), "utf8")
  .replace("/*__CSS__*/", () => brand("theme.css") + css)
  .replace("/*__THEME__*/", () => brand("theme.js"))
  .replace("/*__WORKER__*/", () => worker)
  .replace("/*__MAIN__*/", () => main)
  .replaceAll("__IRIS__", "data:image/svg+xml;base64," + Buffer.from(brand("pulse-iris.svg")).toString("base64"));
writeFileSync(join(out, "viewer.html"), html);
console.log(`viewer.html ${html.length} bytes`);

import { copyFileSync, cpSync } from "node:fs";
for (const file of ["theme.css", "theme.js", "pulse-iris.svg"])
  copyFileSync("../brand/" + file, "dist/" + file);
copyFileSync("index.html", "dist/index.html");
cpSync("src/fonts", "dist/fonts", { recursive: true });

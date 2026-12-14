import { expect, test } from "bun:test";
import { formatNumber, hasTranslation, memory, translate } from "../src/i18n";

test("english stays the default and placeholders interpolate", () => {
  expect(translate("en", "Start recording")).toBe("Start recording");
  expect(translate("en", "CPU contribution", {})).toBe("CPU contribution");
  expect(translate("ru", "Gaps · {n}", { n: 3 })).toBe("Пробелы · 3");
  expect(translate("ru", "Start recording")).toBe("Начать запись");
  expect(translate("ru", "unknown phrase")).toBe("unknown phrase");
});

test("numbers and units follow the locale", () => {
  expect(formatNumber("en", 1234.56, 1)).toBe("1,234.6");
  expect(formatNumber("ru", 1234.56, 1).replace(/\u00a0/g, " ")).toBe("1 234,6");
  expect(memory("en", 2 ** 30)).toBe("1 GiB");
  expect(memory("ru", 2 ** 30)).toBe("1 ГиБ");
  expect(memory("ru", 5 * 2 ** 20)).toBe("5 МиБ");
  expect(memory("ru", null)).toBe("—");
});

test("every literal translated key has a Russian entry", async () => {
  const fs = await import("node:fs");
  const path = await import("node:path");
  const dir = path.resolve(import.meta.dir, "../src");
  const keys = new Set<string>();
  const walk = (folder: string) => {
    for (const entry of fs.readdirSync(folder, { withFileTypes: true })) {
      const full = path.join(folder, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (/\.(ts|tsx)$/.test(entry.name) && entry.name !== "i18n.ts") {
        const text = fs.readFileSync(full, "utf8");
        for (const match of text.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)) {
          keys.add(JSON.parse('"' + match[1] + '"'));
        }
      }
    }
  };
  walk(dir);
  const missing: string[] = [];
  for (const key of keys) {
    if (!hasTranslation(key)) missing.push(key);
  }
  expect(missing).toEqual([]);
});

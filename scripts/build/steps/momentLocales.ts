// Moment locales as separate files, loaded on demand

import fs from "fs";
import path from "path";
import { DIST_DIR, NODE_MODULES_DIR } from "../config.ts";

/**
 * Подоконник 6.1.4: раньше `moment/min/locales` — даты на всех языках сразу, 300 КБ — лежал внутри верхней панели,
 * дока и календаря, и каждое окно держало их в памяти. Теперь каждый язык — свой файл `dist/moment/<язык>.js`,
 * страница загружает один нужный (libs/ui/svelte/utils/momentLocale.ts).
 */
export function extractMomentLocales(): void {
  const src = path.join(NODE_MODULES_DIR, "moment/locale");
  const out = path.join(DIST_DIR, "moment");
  fs.mkdirSync(out, { recursive: true });
  for (const file of fs.readdirSync(src)) {
    if (!file.endsWith(".js")) continue;
    // the UMD wrapper takes the CommonJS branch: `require("../moment")` returns the moment of the page
    const code = fs.readFileSync(path.join(src, file), "utf8");
    fs.writeFileSync(
      path.join(out, file),
      `export default function (moment) {\nconst module = { exports: {} }, exports = module.exports, require = () => moment;\n${code}\n}\n`,
    );
  }
}

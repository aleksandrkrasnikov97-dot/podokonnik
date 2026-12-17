import type { ThemeId } from "@seelen-ui/lib/types";

import { settings } from "../../state/mod.ts";

export const DEFAULT_THEME = "@default/theme" as ThemeId;
/** вид панелей — переменные стандартной темы (default/metadata.yml → settings) */
export const VARS = {
  custom: ["--pk-panel-custom", "1"],
  color: ["--pk-panel-color", "#000000"],
  dock: ["--pk-dock-alpha", "0.75"],
  bar: ["--pk-bar-alpha", "0.75"],
  items: ["--pk-items-alpha", "1"],
  round: ["--pk-round", "1"],
  style: ["--pk-style", "1"],
  glow: ["--pk-glow", "0"],
  glowColor: ["--pk-glow-color", "#ffffff"],
  sheen: ["--pk-sheen", "1"],
  magnify: ["--pk-magnify", "1"],
  link: ["--pk-link", "1"],
  scale: ["--pk-ui-scale", "1"],
} as const;
export type VarKey = keyof typeof VARS;

export function getVar(k: VarKey): string {
  const [name, def] = VARS[k];
  return settings.value.byTheme[DEFAULT_THEME]?.[name] ?? def;
}


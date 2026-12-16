// Оформление виджета. Плитка собрана из слоёв: фон, свечение акцента, отблеск, светящийся край —
// у каждого слоя своя сила, её можно подкрутить в настройках (−1 — как задумано для выбранного оформления).
import type { DeskItem } from "./state.svelte.ts";

function hex(c: string | undefined, fallback: string) {
  return /^#[0-9a-f]{6}$/i.test(c ?? "") ? c! : fallback;
}

function alpha(c: string, a: number) {
  return `color-mix(in srgb, ${c} ${Math.round(Math.max(0, Math.min(100, a)))}%, transparent)`;
}

function pick(v: number | undefined, auto: number) {
  return typeof v === "number" && v >= 0 ? Math.min(100, v) : auto;
}

export const FONTS: Record<string, string> = {
  "": `"Segoe UI Variable Display", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`,
  strict: `Bahnschrift, "Segoe UI Variable Display", "Segoe UI", sans-serif`,
  mono: `"Cascadia Mono", "Cascadia Code", Consolas, monospace`,
  serif: `Georgia, "Cambria", "Times New Roman", serif`,
  hand: `"Ink Free", "Segoe Print", "Comic Sans MS", cursive`,
};

/** сколько чего у каждого оформления «как задумано» */
export const STYLE_DEFAULTS: Record<DeskItem["style"], { tint: number; glow: number; edge: number }> = {
  glass: { tint: 12, glow: 35, edge: 70 },
  night: { tint: 100, glow: 45, edge: 12 },
  ocean: { tint: 100, glow: 40, edge: 25 },
  light: { tint: 100, glow: 35, edge: 20 },
  custom: { tint: 80, glow: 0, edge: 0 },
};

export function themeVars(it: DeskItem, blurOk = true): string {
  const acc = hex(it.accent, "#7db3ff");
  const style = it.style in STYLE_DEFAULTS ? it.style : "glass";
  // 6.1.4: без настоящего размытия (новые Windows 11) «Стекло» плотнее — иначе текст теряется на обоях
  const d = style === "glass" && !blurOk ? { ...STYLE_DEFAULTS.glass, tint: 58 } : STYLE_DEFAULTS[style];
  const tint = pick(it.tint, style === "custom" ? (it.alpha ?? d.tint) : d.tint);
  const glow = pick(it.glow, d.glow) / 100;
  const edge = pick(it.edge, d.edge) / 100;
  const sheen = it.sheen !== false;

  let bg: string;
  let glowBg: string;
  let fg: string;
  let on: string;
  let solid: string;
  let dark = true;

  switch (style) {
    case "ocean":
      bg = `linear-gradient(150deg, color-mix(in srgb, ${acc} 55%, #0b1d52) 0%, color-mix(in srgb, ${acc} 35%, #0d1640) 100%)`;
      glowBg = `radial-gradient(90% 80% at 15% 0%, ${alpha("#ffffff", 40)}, transparent 60%)`;
      fg = `color-mix(in srgb, ${acc} 25%, #ffffff)`;
      on = `color-mix(in srgb, ${acc} 60%, #0b1638)`;
      solid = "#ffffff";
      break;
    case "light":
      bg = "linear-gradient(160deg, #fbfcff 0%, #eef2fa 100%)";
      glowBg = `radial-gradient(110% 90% at 100% 100%, ${alpha(acc, 85)}, transparent 60%)`;
      fg = `color-mix(in srgb, ${acc} 65%, #0b1530)`;
      on = "#ffffff";
      solid = `color-mix(in srgb, ${acc} 80%, #0b1530)`;
      dark = false;
      break;
    case "custom": {
      const b = hex(it.bg, "#14161c");
      bg = b;
      glowBg = `radial-gradient(95% 85% at 100% 110%, ${acc}, transparent 62%)`;
      fg = hex(it.text, "#ffffff");
      on = b;
      solid = fg;
      break;
    }
    case "night":
      bg = "linear-gradient(160deg, #1a2030 0%, #121722 60%, #10141d 100%)";
      glowBg = `radial-gradient(95% 85% at 100% 110%, ${acc}, transparent 62%), radial-gradient(70% 60% at 0% 0%, ${alpha(acc, 20)}, transparent 70%)`;
      fg = `color-mix(in srgb, ${acc} 80%, #ffffff)`;
      on = "#111622";
      solid = acc;
      break;
    default:
      // «Стекло»: под плиткой размытый рабочий стол (его рисует Windows); сверху — едва заметная дымка
      bg = "#0a0e16";
      glowBg = `radial-gradient(110% 95% at 100% 115%, ${acc}, transparent 62%)`;
      fg = "#ffffff";
      on = "#0c1018";
      solid = `color-mix(in srgb, ${acc} 65%, #ffffff)`;
  }

  if (/^#[0-9a-f]{6}$/i.test(it.fg ?? "")) fg = it.fg!;

  // светящийся край: ярче сверху слева, где «свет», и чуть-чуть снизу справа
  const edgeBg =
    edge > 0
      ? `linear-gradient(140deg, ${alpha("#ffffff", 95)} 0%, ${alpha("#ffffff", 28)} 26%, ${alpha("#ffffff", 6)} 55%, ${alpha("#ffffff", 40)} 100%)`
      : "none";
  // отблеск: «иней» сверху, мягкое световое пятно и полоса по диагонали, как на стекле
  const sheenBg = sheen
    ? [
        `radial-gradient(120% 70% at 10% -10%, ${alpha("#ffffff", dark ? 24 : 60)}, transparent 55%)`,
        `linear-gradient(115deg, transparent 36%, ${alpha("#ffffff", dark ? 7 : 20)} 43%, transparent 51%)`,
        `linear-gradient(180deg, ${alpha("#ffffff", dark ? 8 : 0)} 0%, transparent 45%)`,
      ].join(", ")
    : "none";
  const inset =
    edge > 0
      ? `inset 0 1px 0 ${alpha("#ffffff", 35 * edge + 5)}, inset 0 -12px 30px ${alpha("#ffffff", 5 * edge)}`
      : "none";
  const tshadow = it.shadow !== false && dark ? `0 1px 2px ${alpha("#000000", 30)}, 0 0 14px ${alpha("#000000", 12)}` : "none";

  return [
    `--w-bg: ${bg}`,
    `--w-bg-op: ${tint / 100}`,
    `--w-glow: ${glowBg}`,
    `--w-glow-op: ${glow}`,
    `--w-sheen: ${sheenBg}`,
    `--w-edge: ${edgeBg}`,
    `--w-edge-op: ${edge}`,
    `--w-inset: ${inset}`,
    `--w-tshadow: ${tshadow}`,
    `--w-font: ${FONTS[it.font ?? ""] ?? FONTS[""]}`,
    `--w-op: ${Math.max(15, Math.min(100, it.opacity ?? 100)) / 100}`,
    `--w-ts: ${Math.max(50, Math.min(200, it.textScale ?? 100)) / 100}`,
    `--w-radius: ${Math.max(0, Math.min(40, it.radius ?? 22))}px`,
    // основной текст, приглушённый, совсем тихий
    `--w-fg: ${fg}`,
    `--w-fg2: ${alpha(fg, 68)}`,
    `--w-fg3: ${alpha(fg, 40)}`,
    // подложки кнопок и линии
    `--w-key: ${alpha(fg, style === "glass" ? 14 : 9)}`,
    `--w-key-hover: ${alpha(fg, style === "glass" ? 24 : 16)}`,
    `--w-line: ${alpha(fg, 22)}`,
    // залитый акцент (сегодня в календаре, «=» в калькуляторе) и текст на нём
    `--w-solid: ${solid}`,
    `--w-on: ${on}`,
  ].join(";");
}

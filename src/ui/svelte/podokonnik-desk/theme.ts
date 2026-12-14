// Оформление виджета: тёмная плитка с мягким свечением акцентного цвета, весь текст — оттенками акцента.
// Цвета считает браузер (color-mix), поэтому любой акцент даёт согласованную палитру.
import type { DeskItem } from "./state.svelte.ts";

function hex(c: string | undefined, fallback: string) {
  return /^#[0-9a-f]{6}$/i.test(c ?? "") ? c! : fallback;
}

function alpha(c: string, a: number) {
  return `color-mix(in srgb, ${c} ${Math.round(a)}%, transparent)`;
}

export function themeVars(it: DeskItem): string {
  const acc = hex(it.accent, "#7db3ff");
  let v: { bg: string; glow: string; fg: string; on: string; solid: string; border: string };

  switch (it.style) {
    case "ocean":
      v = {
        bg: `linear-gradient(150deg, color-mix(in srgb, ${acc} 55%, #0b1d52) 0%, color-mix(in srgb, ${acc} 35%, #0d1640) 100%)`,
        glow: `radial-gradient(90% 80% at 15% 0%, ${alpha("#ffffff", 16)}, transparent 60%)`,
        fg: `color-mix(in srgb, ${acc} 25%, #ffffff)`,
        on: `color-mix(in srgb, ${acc} 60%, #0b1638)`,
        solid: "#ffffff",
        border: "none",
      };
      break;
    case "glass":
      // под плиткой — размытый рабочий стол (Windows); сверху лёгкая тёмная дымка, блик и свечение акцента
      v = {
        bg: `linear-gradient(160deg, ${alpha("#ffffff", 10)} 0%, ${alpha("#ffffff", 3)} 45%, transparent 100%), ${alpha("#0c1018", 34)}`,
        glow: `radial-gradient(110% 95% at 100% 110%, ${alpha(acc, 26)}, transparent 60%)`,
        fg: "#ffffff",
        on: "#0c1018",
        solid: `color-mix(in srgb, ${acc} 70%, #ffffff)`,
        border: `1px solid ${alpha("#ffffff", 16)}`,
      };
      break;
    case "light":
      v = {
        bg: "linear-gradient(160deg, #fbfcff 0%, #eef2fa 100%)",
        glow: `radial-gradient(110% 90% at 100% 100%, ${alpha(acc, 30)}, transparent 60%)`,
        fg: `color-mix(in srgb, ${acc} 65%, #0b1530)`,
        on: "#ffffff",
        solid: `color-mix(in srgb, ${acc} 80%, #0b1530)`,
        border: `1px solid ${alpha("#0b1530", 7)}`,
      };
      break;
    case "custom": {
      const bg = hex(it.bg, "#14161c");
      const fg = hex(it.text, "#ffffff");
      v = {
        bg: alpha(bg, Math.max(0, Math.min(100, it.alpha ?? 80))),
        glow: "none",
        fg,
        on: bg,
        solid: fg,
        border: it.borderW > 0 ? `${it.borderW}px solid ${alpha(hex(it.border, "#ffffff"), 60)}` : "none",
      };
      break;
    }
    default:
      // «Ночь» — как Подоконник: глубокий тёмно-синий и свечение из нижнего угла
      v = {
        bg: "linear-gradient(160deg, #1a2030 0%, #121722 60%, #10141d 100%)",
        glow: `radial-gradient(95% 85% at 100% 110%, ${alpha(acc, 42)}, transparent 62%), radial-gradient(70% 60% at 0% 0%, ${alpha(acc, 8)}, transparent 70%)`,
        fg: `color-mix(in srgb, ${acc} 80%, #ffffff)`,
        on: "#111622",
        solid: acc,
        border: "none",
      };
  }

  return [
    `--w-bg: ${v.bg}`,
    `--w-glow: ${v.glow}`,
    `--w-border: ${v.border}`,
    `--w-radius: ${Math.max(0, Math.min(40, it.radius ?? 22))}px`,
    // основной текст, приглушённый, совсем тихий
    `--w-fg: ${v.fg}`,
    `--w-fg2: ${alpha(v.fg, 62)}`,
    `--w-fg3: ${alpha(v.fg, 34)}`,
    // подложки кнопок и линии
    `--w-key: ${alpha(v.fg, 9)}`,
    `--w-key-hover: ${alpha(v.fg, 16)}`,
    `--w-line: ${alpha(v.fg, 18)}`,
    // залитый акцент (сегодня в календаре, «=» в калькуляторе) и текст на нём
    `--w-solid: ${v.solid}`,
    `--w-on: ${v.on}`,
  ].join(";");
}

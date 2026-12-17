// Подоконник 6.1.4: просили «несколько своих тем» — сохранить, как сейчас выглядят док и верхняя панель (цвет,
// стекло, прозрачность, скругление, размеры, где стоят), под своим именем и переключаться одной кнопкой.
// Здесь — чистая часть (проверяется тестом без интерфейса).
import type { FancyToolbarSettings, SeelenWegSettings, Settings, ThemeId } from "@seelen-ui/lib/types";

export const WEG_KEYS = ["size", "spaceBetweenItems", "padding", "margin", "mode", "position"] as const;
export const BAR_KEYS = ["itemSize", "margin", "position"] as const;
export const MAX_STYLES = 30;

const WEG = "@seelen/weg";
const BAR = "@seelen/fancy-toolbar";

export interface LookStyle {
  name: string;
  /** переменные стандартной темы (--pk-…), как в настройках */
  vars: Record<string, string>;
  weg: Partial<Pick<SeelenWegSettings, (typeof WEG_KEYS)[number]>>;
  bar: Partial<Pick<FancyToolbarSettings, (typeof BAR_KEYS)[number]>>;
}

function pick<T extends object, K extends keyof T>(obj: T | undefined, keys: readonly K[]): Partial<Pick<T, K>> {
  const out: Partial<Pick<T, K>> = {};
  for (const k of keys) if (obj && obj[k] !== undefined) out[k] = obj[k];
  return out;
}

/** как выглядит сейчас */
export function snapshot(name: string, s: Settings, theme: ThemeId, varNames: readonly string[]): LookStyle {
  const cur = s.byTheme[theme] ?? {};
  const vars: Record<string, string> = {};
  for (const n of varNames) if (cur[n] !== undefined) vars[n] = cur[n]!;
  return {
    name,
    vars,
    weg: pick(s.byWidget[WEG] as SeelenWegSettings | undefined, WEG_KEYS),
    bar: pick(s.byWidget[BAR] as FancyToolbarSettings | undefined, BAR_KEYS),
  };
}

/** надеть стиль: наши переменные — ровно из стиля (чего нет — по умолчанию), размеры и места дока и панели */
export function applyStyle(s: Settings, st: LookStyle, theme: ThemeId, varNames: readonly string[]): Settings {
  const cur = { ...(s.byTheme[theme] ?? {}) };
  for (const n of varNames) delete cur[n];
  for (const [k, v] of Object.entries(st.vars)) if (varNames.includes(k)) cur[k] = v;
  return {
    ...s,
    byTheme: { ...s.byTheme, [theme]: cur },
    byWidget: {
      ...s.byWidget,
      [WEG]: { ...s.byWidget[WEG], ...pick(st.weg, WEG_KEYS) },
      [BAR]: { ...s.byWidget[BAR], ...pick(st.bar, BAR_KEYS) },
    },
  };
}

/** тот же вид (имя не важно) */
export function sameLook(a: LookStyle, b: LookStyle, varNames: readonly string[]): boolean {
  const norm = (x: LookStyle) =>
    JSON.stringify([
      varNames.map((n) => x.vars[n] ?? null),
      WEG_KEYS.map((k) => x.weg[k] ?? null),
      BAR_KEYS.map((k) => x.bar[k] ?? null),
    ]);
  return norm(a) === norm(b);
}

/** сохранить под именем: то же имя — заменяем, новое — в начало */
export function upsert(list: LookStyle[], st: LookStyle): LookStyle[] {
  const rest = list.filter((x) => x.name.trim().toLowerCase() !== st.name.trim().toLowerCase());
  return [st, ...rest].slice(0, MAX_STYLES);
}

const isNum = (v: unknown) => typeof v === "number" && Number.isFinite(v);
const isStr = (v: unknown) => typeof v === "string" && v.length < 200;

/** файл мог испортиться или прийти из чужой копии — берём только похожее на стили */
export function parseStyles(text: string, varNames: readonly string[]): LookStyle[] {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return [];
  }
  if (!Array.isArray(raw)) return [];
  const out: LookStyle[] = [];
  for (const r of raw) {
    if (!r || typeof r !== "object" || !isStr(r.name) || !r.name.trim()) continue;
    const vars: Record<string, string> = {};
    for (const n of varNames) if (isStr(r.vars?.[n])) vars[n] = r.vars[n];
    const weg: LookStyle["weg"] = {};
    for (const k of WEG_KEYS) {
      const v = r.weg?.[k];
      if (k === "mode" || k === "position" ? isStr(v) : isNum(v)) (weg as Record<string, unknown>)[k] = v;
    }
    const bar: LookStyle["bar"] = {};
    for (const k of BAR_KEYS) {
      const v = r.bar?.[k];
      if (k === "position" ? isStr(v) : isNum(v)) (bar as Record<string, unknown>)[k] = v;
    }
    out.push({ name: r.name.trim().slice(0, 60), vars, weg, bar });
  }
  return out.slice(0, MAX_STYLES);
}

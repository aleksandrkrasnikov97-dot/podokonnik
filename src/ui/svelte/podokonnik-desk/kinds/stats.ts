// Подоконник 6.1.4: виджеты «Погода», «Нагрузка» и «Интернет» — чистая часть (проверяется тестом без окна).
import type { Core, Gpu, Memory, NetworkStatistics } from "@seelen-ui/lib/types";

const clamp = (v: number) => Math.max(0, Math.min(100, v));

/** процессор — средняя загрузка всех ядер, % */
export function cpuPercent(cores: Core[]): number | null {
  const ok = cores.filter((c) => Number.isFinite(c.usage));
  if (!ok.length) return null;
  return clamp(ok.reduce((a, c) => a + c.usage, 0) / ok.length);
}

/** память — сколько занято, % */
export function memPercent(m: Memory | null): number | null {
  if (!m || !m.total) return null;
  return clamp(((m.total - m.free) / m.total) * 100);
}

/** «5,2 из 16 ГБ» — сколько памяти занято */
export function memText(m: Memory | null, locale: string, gb: string): string {
  if (!m || !m.total) return "";
  const f = (b: number) => (b / 1024 ** 3).toLocaleString(locale, { maximumFractionDigits: 1 });
  return `${f(m.total - m.free)} / ${f(m.total)} ${gb}`;
}

/** видеокарта — самая занятая (как в диспетчере задач); нет счётчиков — null */
export function gpuPercent(gpus: Gpu[]): number | null {
  const ok = gpus.filter((g) => Number.isFinite(g.usage));
  if (!ok.length) return null;
  return clamp(Math.max(...ok.map((g) => g.usage)));
}

/** скорость сети, байт/с: берём самый быстрый адаптер, а не сумму — у VPN тот же трафик идёт дважды */
export function netRates(list: NetworkStatistics[]): { down: number; up: number } {
  let down = 0;
  let up = 0;
  for (const n of list) {
    if (/loopback/i.test(n.name)) continue;
    down = Math.max(down, n.received || 0);
    up = Math.max(up, n.transmitted || 0);
  }
  return { down, up };
}

/** байт/с → «12,4» и «Мбит/с» (как скорость интернета у провайдера) */
export function speed(bytesPerSec: number, locale: string, units: [string, string, string]): [string, string] {
  const kbit = (Math.max(0, bytesPerSec) * 8) / 1000;
  const n = (v: number, d: number) => v.toLocaleString(locale, { maximumFractionDigits: d, minimumFractionDigits: 0 });
  if (kbit < 1000) return [n(Math.round(kbit), 0), units[0]];
  const mbit = kbit / 1000;
  if (mbit < 1000) return [n(mbit, mbit < 100 ? 1 : 0), units[1]];
  return [n(mbit / 1000, 2), units[2]];
}

/** последние значения для графика; старые уходят влево */
export function pushHistory(list: number[], v: number, max = 40): number[] {
  const out = [...list, v];
  return out.length > max ? out.slice(out.length - max) : out;
}

/** путь линии графика в рамке w×h (0 — внизу) */
export function sparkPath(list: number[], w: number, h: number): string {
  if (list.length < 2) return "";
  const top = Math.max(...list, 1);
  const step = w / (list.length - 1);
  return list
    .map((v, i) => `${i ? "L" : "M"}${(i * step).toFixed(1)} ${(h - (v / top) * h).toFixed(1)}`)
    .join(" ");
}

export type Sky = "clear" | "night" | "partly" | "cloudy" | "fog" | "drizzle" | "rain" | "snow" | "storm";

/** код погоды WMO → картинка */
export function sky(code: number, day = true): Sky {
  if (code === 0) return day ? "clear" : "night";
  if (code === 1 || code === 2) return day ? "partly" : "night";
  if (code === 3) return "cloudy";
  if (code === 45 || code === 48) return "fog";
  if (code >= 51 && code <= 57) return "drizzle";
  if ((code >= 61 && code <= 67) || (code >= 80 && code <= 82)) return "rain";
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return "snow";
  if (code >= 95) return "storm";
  return "cloudy";
}

/** «+5°», «−3°», «0°» (настоящий минус, не дефис) */
export function temp(t: number): string {
  const r = Math.round(t);
  return r > 0 ? `+${r}°` : r < 0 ? `−${-r}°` : "0°";
}

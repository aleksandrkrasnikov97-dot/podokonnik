// Подоконник 6.1.4: «Музыкальный остров» — чистая часть (проверяется тестом без окна).
import type { MediaPlayer, PodokonnikMusicState, Rect } from "@seelen-ui/lib/types";

export interface NowPlaying {
  kind: "sys" | "own";
  /** id сеанса Windows (для кнопок); у своей музыки — "" */
  umid: string;
  title: string;
  sub: string;
  /** путь к обложке (ещё не через convertFileSrc) */
  thumb: string;
  playing: boolean;
  /** мс; end = 0 — без перемотки (радио, своя музыка) */
  pos: number;
  end: number;
}

/** то же, что у плеера на рабочем столе: что играет в Windows, потом музыка Подоконника, потом последняя пауза */
export function pickNow(
  sessions: MediaPlayer[],
  music: PodokonnikMusicState | null,
  now: number,
  labels: { unknown: string; podokonnik: string; radio: string },
): NowPlaying | null {
  const ownOn = !!music && (music.settings.on || music.settings.radioOn) && !!music.title;
  const sys = sessions.find((s) => s.playing) ??
    (ownOn ? undefined : (sessions.find((s) => s.default) ?? sessions[0]));
  if (sys) {
    const tl = sys.timeline;
    const end = tl.end / 1e6;
    let pos = tl.position / 1e6;
    if (sys.playing && tl.lastUpdatedTime > 0) pos += Math.max(0, now - tl.lastUpdatedTime);
    return {
      kind: "sys",
      umid: sys.umid,
      title: sys.title || labels.unknown,
      sub: sys.author || sys.owner.name,
      thumb: sys.thumbnail ?? "",
      playing: sys.playing,
      pos: end > 0 ? Math.min(pos, end) : 0,
      end: end > 0 ? end : 0,
    };
  }
  if (ownOn && music) {
    return {
      kind: "own",
      umid: "",
      title: music.title,
      sub: music.settings.radioOn ? labels.radio : labels.podokonnik,
      thumb: "",
      playing: music.status === "playing" || music.status === "radio",
      pos: 0,
      end: 0,
    };
  }
  return null;
}

/** после паузы остров ещё немного виден, потом прячется */
export const LINGER_MS = 8000;

export function shouldShow(
  np: NowPlaying | null,
  opts: { now: number; lastPlaying: number; hovered: boolean; fullscreen: boolean },
): boolean {
  if (!np || opts.fullscreen) return false;
  return np.playing || opts.hovered || opts.now - opts.lastPlaying < LINGER_MS;
}

/** высота верхней панели, если она сверху (логические пиксели) — остров встаёт под неё */
export function barOffset(bar: { enabled?: boolean; position?: string; itemSize?: number; padding?: number; margin?: number } | undefined): number {
  if (!bar || bar.enabled === false || bar.position !== "Top") return 0;
  return (bar.itemSize ?? 0) + (bar.padding ?? 0) * 2 + (bar.margin ?? 0) * 2;
}

/** окно острова по центру сверху монитора, в физических пикселях */
export function islandRect(monitor: Rect, scale: number, top: number, w: number, h: number): Rect {
  const width = Math.round(w * scale);
  const height = Math.round(h * scale);
  const cx = Math.round((monitor.left + monitor.right) / 2);
  const y = monitor.top + Math.round(top * scale);
  const left = cx - Math.round(width / 2);
  return { left, top: y, right: left + width, bottom: y + height };
}

export function mmss(ms: number): string {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

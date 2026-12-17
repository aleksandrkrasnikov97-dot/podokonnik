import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import { cursorPosition, monitorFromPoint } from "@tauri-apps/api/window";
import { GRID, type Rect, snapToFreeCell } from "./grid.ts";

export type DeskKind = "calc" | "clock" | "note" | "calendar" | "player" | "folder" | "weather" | "system" | "net";

/** программа в папке на рабочем столе */
export type DeskApp = {
  path: string;
  umid: string | null;
  name: string;
};
export type DeskSize = "s" | "m" | "l";

export interface DeskItem {
  id: string;
  kind: DeskKind;
  x: number;
  y: number;
  w: number;
  h: number;
  locked: boolean;
  bg: string;
  alpha: number;
  border: string;
  borderW: number;
  radius: number;
  text: string;
  note: string;
  style: "night" | "ocean" | "glass" | "light" | "custom";
  accent: string;
  variant: string;
  size: DeskSize | "";
  title: string;
  edited: number;
  /** тонкая настройка: −1 — как задумано оформлением */
  tint: number;
  glow: number;
  edge: number;
  sheen: boolean;
  shadow: boolean;
  font: string;
  /** свой цвет текста ("" — авто) */
  fg: string;
  /** плеер: размытая обложка вместо фона */
  coverBg: boolean;
  /** общая прозрачность, масштаб окна и размер текста — в процентах */
  opacity: number;
  zoom: number;
  textScale: number;
  /** толщина шрифта: "" обычная, light, bold */
  weight: string;
  /** «Стекло»: размытие под плиткой */
  blur: boolean;
  /** папка: программы внутри */
  apps: DeskApp[];
  /** погода: свой город ("" — город из «Как на улице») */
  city: string;
}

/** размеры, в точках интерфейса — пропорции виджетов macOS, кратные шагу сетки (24), чтобы соседние
 *  виджеты вставали ровно; калькулятор вытянут вверх; маленькая папка — размером со значок */
export const SIZES: Record<DeskKind, Record<DeskSize, [number, number]>> = {
  clock: { s: [168, 168], m: [360, 168], l: [360, 384] },
  calendar: { s: [168, 168], m: [360, 168], l: [360, 384] },
  note: { s: [168, 168], m: [360, 168], l: [360, 384] },
  calc: { s: [216, 288], m: [240, 360], l: [288, 432] },
  player: { s: [168, 168], m: [360, 168], l: [360, 384] },
  folder: { s: [96, 120], m: [360, 168], l: [360, 384] },
  weather: { s: [168, 168], m: [360, 168], l: [360, 384] },
  system: { s: [168, 168], m: [360, 168], l: [360, 384] },
  net: { s: [168, 168], m: [360, 168], l: [360, 384] },
};

/** 6.1.4: поставить виджет в ближайшую свободную клетку сетки — мимо других виджетов и значков */
async function freeCell(id: string, want: Rect): Promise<{ x: number; y: number }> {
  const dpr = globalThis.devicePixelRatio || 1;
  const m = await monitorFromPoint(want.x + want.w / 2, want.y + want.h / 2);
  const area: Rect = m
    ? { x: m.workArea.position.x, y: m.workArea.position.y, w: m.workArea.size.width, h: m.workArea.size.height }
    : { x: 0, y: 0, w: 1920, h: 1040 };
  const list = (await invoke(SeelenCommand.PodokonnikDeskList).catch(() => [])) as unknown as DeskItem[];
  const widgets: Rect[] = list
    .filter((it) => it.id !== id && it.w > 0 && it.h > 0)
    .map((it) => ({ x: it.x, y: it.y, w: it.w, h: it.h }));
  const flat = await invoke(SeelenCommand.PodokonnikDeskIcons).catch(() => [] as number[]);
  const icons: Rect[] = [];
  for (let i = 0; i + 3 < flat.length; i += 4) {
    icons.push({ x: flat[i]!, y: flat[i + 1]!, w: flat[i + 2]!, h: flat[i + 3]! });
  }
  return snapToFreeCell(want, area, widgets, icons, GRID * dpr);
}

let item = $state<DeskItem | null>(null);
/** размер, который виджет только что поставил сам (чтобы не счесть его ручным растягиванием) */
let expected: { w: number; h: number } | null = null;
/** папка раскрыта: окно временно больше — его место и размер не сохраняем */
let hold = false;
let folderOpen = $state(false);
let beforeExpand: { x: number; y: number; w: number; h: number } | null = null;

function debounce<T extends unknown[]>(fn: (...a: T) => void, ms: number) {
  let t: ReturnType<typeof setTimeout> | undefined;
  return (...a: T) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms);
  };
}

function zoomOf(it: DeskItem | null) {
  const z = it?.zoom ?? 100;
  return Math.max(40, Math.min(250, z > 0 ? z : 100)) / 100;
}

function px(kind: DeskKind, size: DeskSize): [number, number] {
  const dpr = (globalThis.devicePixelRatio || 1) * zoomOf(item);
  const [w, h] = (SIZES[kind] ?? SIZES.note)[size] ?? [170, 170];
  return [Math.round(w * dpr), Math.round(h * dpr)];
}

class DeskState {
  get item() {
    return item;
  }

  /** папка раскрыта (окно временно увеличено) */
  get folderOpen() {
    return folderOpen;
  }

  /** пришёл новый вид виджета от фона; если сменился размер (из меню или настроек) — растянуть окно */
  receive(next: DeskItem | null) {
    const prev = item;
    item = next;
    if (!prev || !next) return;
    if (next.size && next.size !== prev.size) {
      this.applySize(next.size).catch(console.error);
    } else if ((next.zoom ?? 100) !== (prev.zoom ?? 100)) {
      this.applyZoom(zoomOf(next) / zoomOf(prev)).catch(console.error);
    }
  }

  /** поменяли масштаб: стандартный размер пересчитать, растянутый вручную — увеличить в столько же раз */
  setZoom(zoom: number) {
    if (!item) return;
    const prev = zoomOf(item);
    this.patch({ zoom });
    if (item.size) this.applySize(item.size).catch(console.error);
    else this.applyZoom(zoomOf(item) / prev).catch(console.error);
  }

  private async applyZoom(k: number) {
    if (!item || Math.abs(k - 1) < 0.001) return;
    const p = await Widget.self.window.outerPosition();
    const s = await Widget.self.window.outerSize();
    const w = Math.round(s.width * k);
    const h = Math.round(s.height * k);
    expected = { w, h };
    await Widget.self.setPosition({ left: p.x, top: p.y, right: p.x + w, bottom: p.y + h });
  }

  /** поменять и сохранить поля виджета */
  patch(p: Partial<DeskItem>) {
    if (!item) return;
    item = { ...item, ...p };
    invoke(SeelenCommand.PodokonnikDeskUpdate, { id: item.id, patch: p as never }).catch(console.error);
  }

  setSize(size: DeskSize) {
    if (!item) return;
    if (item.size !== size) this.patch({ size });
    this.applySize(size).catch(console.error);
  }

  private async applySize(size: DeskSize) {
    if (!item) return;
    const [w, h] = px(item.kind, size);
    const p = await Widget.self.window.outerPosition();
    expected = { w, h };
    await Widget.self.setPosition({ left: p.x, top: p.y, right: p.x + w, bottom: p.y + h });
  }

  /** поставить окно на место: сохранённое — по сетке и мимо значков; новый виджет — в ближайшую свободную
   *  клетку у правого верхнего угла монитора с курсором */
  async place(index = 0) {
    if (!item) return;
    const dpr = globalThis.devicePixelRatio || 1;
    let { x, y, w, h } = item;
    // стандартный размер — всегда по таблице (её подогнали под сетку)
    if (item.size) [w, h] = px(item.kind, item.size as DeskSize);
    if (item.w <= 0 || item.h <= 0) {
      if (!item.size) [w, h] = px(item.kind, "m");
      const c = await cursorPosition();
      const m = await monitorFromPoint(c.x, c.y);
      const mx = m?.workArea.position.x ?? 0;
      const my = m?.workArea.position.y ?? 0;
      const mw = m?.workArea.size.width ?? 1920;
      x = mx + mw - w;
      y = my + Math.round(24 * dpr);
    }
    // виджеты открываются почти одновременно — по очереди, чтобы двое не заняли одну клетку
    await new Promise((r) => setTimeout(r, Math.max(0, index) * 180));
    const cell = await freeCell(item.id, { x, y, w, h });
    if (cell.x !== item.x || cell.y !== item.y || w !== item.w || h !== item.h) {
      this.patch({ x: cell.x, y: cell.y, w, h });
    }
    expected = { w, h };
    await Widget.self.setPosition({ left: cell.x, top: cell.y, right: cell.x + w, bottom: cell.y + h });
  }

  /** 6.1.4: раскрыть папку — окно растёт до w×h (точки интерфейса), не вылезая за край экрана */
  async expand(w: number, h: number) {
    if (!item) return;
    const win = Widget.self.window;
    const dpr = globalThis.devicePixelRatio || 1;
    const p = await win.outerPosition();
    const s = await win.outerSize();
    if (!beforeExpand) beforeExpand = { x: p.x, y: p.y, w: s.width, h: s.height };
    hold = true;
    folderOpen = true;
    const W = Math.round(w * dpr);
    const H = Math.round(h * dpr);
    const base = beforeExpand;
    // раскрываемся от центра закрытой папки, как на телефоне
    let x = Math.round(base.x + base.w / 2 - W / 2);
    let y = Math.round(base.y + base.h / 2 - H / 2);
    const m = await monitorFromPoint(base.x + base.w / 2, base.y + base.h / 2);
    if (m) {
      const a = m.workArea;
      x = Math.max(a.position.x, Math.min(x, a.position.x + a.size.width - W));
      y = Math.max(a.position.y, Math.min(y, a.position.y + a.size.height - H));
    }
    await Widget.self.setPosition({ left: x, top: y, right: x + W, bottom: y + H });
  }

  /** закрыть папку — вернуть окно на прежнее место */
  async collapse() {
    const b = beforeExpand;
    folderOpen = false;
    if (!b) return;
    beforeExpand = null;
    await Widget.self.setPosition({ left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h });
    setTimeout(() => {
      hold = false;
    }, 700);
  }

  /** запоминать место и размер, когда виджет двигают или тянут за уголок */
  watchRect() {
    const win = Widget.self.window;
    const save = debounce(async () => {
      if (!item || hold) return;
      const p = await win.outerPosition();
      const s = await win.outerSize();
      if (p.x === item.x && p.y === item.y && s.width === item.w && s.height === item.h) return;
      const resizedByHand =
        (s.width !== item.w || s.height !== item.h) &&
        !(expected && Math.abs(expected.w - s.width) <= 2 && Math.abs(expected.h - s.height) <= 2);
      expected = null;
      // отпустили — встаём в ближайшую свободную клетку сетки
      const cell = await freeCell(item.id, { x: p.x, y: p.y, w: s.width, h: s.height });
      if (cell.x !== p.x || cell.y !== p.y) {
        await Widget.self.setPosition({ left: cell.x, top: cell.y, right: cell.x + s.width, bottom: cell.y + s.height });
      }
      this.patch({ x: cell.x, y: cell.y, w: s.width, h: s.height, ...(resizedByHand ? { size: "" as const } : {}) });
    }, 400);
    win.onMoved(save);
    win.onResized(save);
  }
}

export const deskState = new DeskState();

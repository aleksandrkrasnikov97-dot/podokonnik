import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import { cursorPosition, monitorFromPoint } from "@tauri-apps/api/window";
import { type Cells, cellsToPixels, GRID, nearestCells, type Rect, snapToFreeCell } from "./grid.ts";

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
  /** папку сделала раскладка рабочего стола */
  sorted?: boolean;
  /** погода: свой город ("" — город из «Как на улице») */
  city: string;
}

/** Размеры одинаковы у всех видов и считаются в клетках (grid.ts): маленький — одна, средний — две в ширину,
 *  большой — две на две. Уголком виджет растягивается тоже по целым клеткам */
export const SIZES: Record<DeskSize, Cells> = {
  s: { cols: 1, rows: 1 },
  m: { cols: 2, rows: 1 },
  l: { cols: 2, rows: 2 },
};

function sizeName({ cols, rows }: Cells): DeskSize | "" {
  const names = Object.keys(SIZES) as DeskSize[];
  return names.find((n) => SIZES[n].cols === cols && SIZES[n].rows === rows) ?? "";
}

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
let holdTimer: ReturnType<typeof setTimeout> | undefined;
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

/** пикселей экрана в точке этого виджета */
function scale(): number {
  return (globalThis.devicePixelRatio || 1) * zoomOf(item);
}

function px(size: DeskSize): [number, number] {
  return cellsToPixels(SIZES[size] ?? SIZES.s, scale());
}

class DeskState {
  get item() {
    return item;
  }

  /** сколько клеток занимает виджет */
  get cells(): Cells {
    if (!item) return SIZES.s;
    return item.size ? SIZES[item.size] ?? SIZES.s : nearestCells(item.w, item.h, scale());
  }

  /** как раскладывать содержимое: по числу клеток, а не по названию размера — растянуть можно и на 3×1, и на 1×2 */
  get layout(): DeskSize {
    const { cols, rows } = this.cells;
    if (cols < 2) return "s";
    return rows < 2 ? "m" : "l";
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
    const [w, h] = px(size);
    const p = await Widget.self.window.outerPosition();
    expected = { w, h };
    await Widget.self.setPosition({ left: p.x, top: p.y, right: p.x + w, bottom: p.y + h });
  }

  /** 6.1.4: растянуть за уголок — размер меняется сразу на целую клетку, как у виджетов на телефоне */
  async startResize(e: PointerEvent) {
    if (!item || item.locked) return;
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    // быстрый щелчок: уголок отпустили раньше, чем мы узнали место окна
    let released = false;
    const onEarlyEnd = () => (released = true);
    handle.addEventListener("pointerup", onEarlyEnd);
    handle.addEventListener("pointercancel", onEarlyEnd);
    const dpr = globalThis.devicePixelRatio || 1;
    const k = scale();
    const p = await Widget.self.window.outerPosition();
    const s = await Widget.self.window.outerSize();
    const m = await monitorFromPoint(p.x + s.width / 2, p.y + s.height / 2);
    const right = m ? m.workArea.position.x + m.workArea.size.width : Infinity;
    const bottom = m ? m.workArea.position.y + m.workArea.size.height : Infinity;
    let cells = nearestCells(s.width, s.height, k);
    handle.removeEventListener("pointerup", onEarlyEnd);
    handle.removeEventListener("pointercancel", onEarlyEnd);
    if (released) return;
    hold = true;

    const onMove = (ev: PointerEvent) => {
      const next = nearestCells(
        s.width + (ev.screenX - e.screenX) * dpr,
        s.height + (ev.screenY - e.screenY) * dpr,
        k,
      );
      // за край экрана не растягиваем
      while (next.cols > 1 && p.x + cellsToPixels(next, k)[0] > right) next.cols--;
      while (next.rows > 1 && p.y + cellsToPixels(next, k)[1] > bottom) next.rows--;
      if (next.cols === cells.cols && next.rows === cells.rows) return;
      cells = next;
      const [w, h] = cellsToPixels(next, k);
      Widget.self.setPosition({ left: p.x, top: p.y, right: p.x + w, bottom: p.y + h }).catch(console.error);
    };
    const onEnd = async () => {
      handle.removeEventListener("pointermove", onMove);
      handle.removeEventListener("pointerup", onEnd);
      handle.removeEventListener("pointercancel", onEnd);
      hold = false;
      if (!item) return;
      const [w, h] = cellsToPixels(cells, k);
      // стал больше и налез на соседа — подвинется в ближайшее свободное место
      const cell = await freeCell(item.id, { x: p.x, y: p.y, w, h });
      expected = { w, h };
      this.patch({ x: cell.x, y: cell.y, w, h, size: sizeName(cells) });
      await Widget.self.setPosition({ left: cell.x, top: cell.y, right: cell.x + w, bottom: cell.y + h });
    };
    handle.addEventListener("pointermove", onMove);
    handle.addEventListener("pointerup", onEnd);
    handle.addEventListener("pointercancel", onEnd);
  }

  /** поставить окно на место: сохранённое — по сетке и мимо значков; новый виджет — в ближайшую свободную
   *  клетку у правого верхнего угла монитора с курсором */
  async place(index = 0) {
    if (!item) return;
    const dpr = globalThis.devicePixelRatio || 1;
    let { x, y, w, h } = item;
    // размер — всегда целое число клеток: растянутые в прошлых версиях как попало встают на ближайший
    if (item.size) [w, h] = px(item.size as DeskSize);
    else if (w > 0 && h > 0) [w, h] = cellsToPixels(nearestCells(w, h, scale()), scale());
    if (item.w <= 0 || item.h <= 0) {
      if (!item.size) [w, h] = px("s");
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
    clearTimeout(holdTimer);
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
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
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

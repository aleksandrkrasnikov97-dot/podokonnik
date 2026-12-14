import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import { cursorPosition, monitorFromPoint } from "@tauri-apps/api/window";

export type DeskKind = "calc" | "clock" | "note" | "calendar" | "player";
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
}

/** размеры, в точках интерфейса — сетка как у виджетов macOS; калькулятор вытянут вверх */
export const SIZES: Record<DeskKind, Record<DeskSize, [number, number]>> = {
  clock: { s: [170, 170], m: [364, 170], l: [364, 382] },
  calendar: { s: [170, 170], m: [364, 170], l: [364, 382] },
  note: { s: [170, 170], m: [364, 170], l: [364, 382] },
  calc: { s: [210, 300], m: [250, 360], l: [300, 430] },
  player: { s: [170, 170], m: [364, 170], l: [364, 382] },
};

let item = $state<DeskItem | null>(null);
/** размер, который виджет только что поставил сам (чтобы не счесть его ручным растягиванием) */
let expected: { w: number; h: number } | null = null;

function debounce<T extends unknown[]>(fn: (...a: T) => void, ms: number) {
  let t: ReturnType<typeof setTimeout> | undefined;
  return (...a: T) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms);
  };
}

function px(kind: DeskKind, size: DeskSize): [number, number] {
  const dpr = globalThis.devicePixelRatio || 1;
  const [w, h] = (SIZES[kind] ?? SIZES.note)[size] ?? [170, 170];
  return [Math.round(w * dpr), Math.round(h * dpr)];
}

class DeskState {
  get item() {
    return item;
  }

  /** пришёл новый вид виджета от фона; если сменился размер (из меню или настроек) — растянуть окно */
  receive(next: DeskItem | null) {
    const prev = item;
    item = next;
    if (prev && next && next.size && next.size !== prev.size) {
      this.applySize(next.size).catch(console.error);
    }
  }

  /** поменять и сохранить поля виджета */
  patch(p: Partial<DeskItem>) {
    if (!item) return;
    item = { ...item, ...p };
    invoke(SeelenCommand.PodokonnikDeskUpdate, { id: item.id, patch: p }).catch(console.error);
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

  /** поставить окно на сохранённое место; новый виджет — в правый верхний угол монитора с курсором */
  async place(index = 0) {
    if (!item) return;
    const dpr = globalThis.devicePixelRatio || 1;
    let { x, y, w, h } = item;
    if (w <= 0 || h <= 0) {
      [w, h] = px(item.kind, (item.size || "m") as DeskSize);
      const c = await cursorPosition();
      const m = await monitorFromPoint(c.x, c.y);
      const mx = m?.workArea.position.x ?? 0;
      const my = m?.workArea.position.y ?? 0;
      const mw = m?.workArea.size.width ?? 1920;
      // каждый следующий виджет — чуть ниже и левее, чтобы не лечь ровно поверх прошлого
      const shift = (index % 6) * Math.round(28 * dpr);
      x = mx + mw - w - Math.round(40 * dpr) - shift;
      y = my + Math.round(60 * dpr) + shift;
      this.patch({ x, y, w, h });
    }
    expected = { w, h };
    await Widget.self.setPosition({ left: x, top: y, right: x + w, bottom: y + h });
  }

  /** запоминать место и размер, когда виджет двигают или тянут за уголок */
  watchRect() {
    const win = Widget.self.window;
    const save = debounce(async () => {
      if (!item) return;
      const p = await win.outerPosition();
      const s = await win.outerSize();
      if (p.x === item.x && p.y === item.y && s.width === item.w && s.height === item.h) return;
      const resizedByHand =
        (s.width !== item.w || s.height !== item.h) &&
        !(expected && Math.abs(expected.w - s.width) <= 2 && Math.abs(expected.h - s.height) <= 2);
      expected = null;
      this.patch({ x: p.x, y: p.y, w: s.width, h: s.height, ...(resizedByHand ? { size: "" as const } : {}) });
    }, 400);
    win.onMoved(save);
    win.onResized(save);
  }
}

export const deskState = new DeskState();

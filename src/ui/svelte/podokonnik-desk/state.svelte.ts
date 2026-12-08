import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import { cursorPosition, monitorFromPoint } from "@tauri-apps/api/window";

export interface DeskItem {
  id: string;
  kind: "calc" | "clock" | "note" | "calendar";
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
}

/** размер нового виджета, в точках интерфейса */
const DEFAULT_SIZE: Record<DeskItem["kind"], [number, number]> = {
  calc: [260, 370],
  clock: [290, 150],
  note: [280, 260],
  calendar: [290, 300],
};

let item = $state<DeskItem | null>(null);

function debounce<T extends unknown[]>(fn: (...a: T) => void, ms: number) {
  let t: ReturnType<typeof setTimeout> | undefined;
  return (...a: T) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms);
  };
}

class DeskState {
  get item() {
    return item;
  }
  set item(v: DeskItem | null) {
    item = v;
  }

  /** поменять и сохранить поля виджета */
  patch(p: Partial<DeskItem>) {
    if (!item) return;
    item = { ...item, ...p };
    invoke(SeelenCommand.PodokonnikDeskUpdate, { id: item.id, patch: p }).catch(console.error);
  }

  /** поставить окно на сохранённое место; новый виджет — в правый верхний угол монитора с курсором */
  async place(index = 0) {
    if (!item) return;
    const dpr = globalThis.devicePixelRatio || 1;
    let { x, y, w, h } = item;
    if (w <= 0 || h <= 0) {
      const [lw, lh] = DEFAULT_SIZE[item.kind] ?? [280, 260];
      w = Math.round(lw * dpr);
      h = Math.round(lh * dpr);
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
    await Widget.self.setPosition({ left: x, top: y, right: x + w, bottom: y + h });
  }

  /** запоминать место и размер, когда виджет двигают или тянут за угол */
  watchRect() {
    const win = Widget.self.window;
    const save = debounce(async () => {
      if (!item) return;
      const p = await win.outerPosition();
      const s = await win.outerSize();
      if (p.x === item.x && p.y === item.y && s.width === item.w && s.height === item.h) return;
      this.patch({ x: p.x, y: p.y, w: s.width, h: s.height });
    }, 400);
    win.onMoved(save);
    win.onResized(save);
  }
}

export const deskState = new DeskState();

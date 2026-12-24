// Подоконник 6.1.4: виджеты на рабочем столе стоят по сетке, как значки. Шаг сетки — 24 точки,
// между виджетами всегда зазор не меньше шага, значки рабочего стола (папки, ярлыки) не закрываются.
// Чистые функции без Windows — проверяются тестом (grid.test.ts).

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** шаг сетки в точках интерфейса */
export const GRID = 24;

/** клетка виджета: у всех видов она одна, и каждый занимает целое число клеток. Зазор между клетками — шаг сетки,
 *  поэтому широкий виджет ровно накрывает два маленьких */
export const CELL = 168;
export const MAX_COLS = 6;
export const MAX_ROWS = 5;

export interface Cells {
  cols: number;
  rows: number;
}

/** сколько точек занимают n клеток подряд */
export function cellsToPoints(n: number): number {
  return n * CELL + (n - 1) * GRID;
}

/** ближайшее число клеток для длины в пикселях; k — пикселей в точке (масштаб экрана × масштаб виджета) */
export function pointsToCells(length: number, k: number, max: number): number {
  return Math.max(1, Math.min(max, Math.round((length / k + GRID) / (CELL + GRID))));
}

/** размер в пикселях → ближайший целый размер в клетках */
export function nearestCells(w: number, h: number, k: number): Cells {
  return { cols: pointsToCells(w, k, MAX_COLS), rows: pointsToCells(h, k, MAX_ROWS) };
}

/** размер окна в пикселях */
export function cellsToPixels({ cols, rows }: Cells, k: number): [number, number] {
  return [Math.round(cellsToPoints(cols) * k), Math.round(cellsToPoints(rows) * k)];
}

function intersects(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

function inflate(r: Rect, d: number): Rect {
  return { x: r.x - d, y: r.y - d, w: r.w + 2 * d, h: r.h + 2 * d };
}

/**
 * Ближайшая к желаемой свободная клетка сетки внутри рабочей области.
 * @param want где виджет сейчас (или где хотим его поставить), в пикселях экрана
 * @param area рабочая область монитора (без панели задач), в пикселях экрана
 * @param widgets другие виджеты — до них нужен зазор в один шаг
 * @param icons значки рабочего стола — на них нельзя ложиться
 * @param step шаг сетки в пикселях экрана (24 точки × масштаб)
 */
export function snapToFreeCell(want: Rect, area: Rect, widgets: Rect[], icons: Rect[], step: number): { x: number; y: number } {
  const s = Math.max(1, Math.round(step));
  const minX = area.x + s;
  const minY = area.y + s;
  const maxX = area.x + area.w - want.w - s;
  const maxY = area.y + area.h - want.h - s;
  // виджет больше экрана — просто прижимаем к углу
  if (maxX < minX || maxY < minY) return { x: Math.max(area.x, minX), y: Math.max(area.y, minY) };

  const cols = Math.floor((maxX - minX) / s);
  const rows = Math.floor((maxY - minY) / s);
  const cellX = (i: number) => minX + i * s;
  const cellY = (j: number) => minY + j * s;

  const wantI = Math.min(cols, Math.max(0, Math.round((want.x - minX) / s)));
  const wantJ = Math.min(rows, Math.max(0, Math.round((want.y - minY) / s)));

  const blockers = [...widgets.map((r) => inflate(r, s - 1)), ...icons];
  const free = (i: number, j: number) => {
    const r = { x: cellX(i), y: cellY(j), w: want.w, h: want.h };
    return !blockers.some((b) => intersects(r, b));
  };

  // обходим клетки кольцами от желаемой — первая свободная и есть ближайшая
  const maxR = Math.max(cols, rows) + 1;
  for (let r = 0; r <= maxR; r++) {
    let best: { i: number; j: number; d: number } | null = null;
    for (let dj = -r; dj <= r; dj++) {
      for (let di = -r; di <= r; di++) {
        if (Math.max(Math.abs(di), Math.abs(dj)) !== r) continue;
        const i = wantI + di;
        const j = wantJ + dj;
        if (i < 0 || j < 0 || i > cols || j > rows) continue;
        if (!free(i, j)) continue;
        const d = di * di + dj * dj;
        if (!best || d < best.d) best = { i, j, d };
      }
    }
    if (best) return { x: cellX(best.i), y: cellY(best.j) };
  }
  // всё занято — хотя бы по сетке
  return { x: cellX(wantI), y: cellY(wantJ) };
}

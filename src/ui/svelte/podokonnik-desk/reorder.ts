// Подоконник 6.1.4: куда встанет значок, который ведут пальцем по раскрытой папке. Чистые функции, проверяются тестом.

export interface Tile {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** место, над которым сейчас указатель (по центрам плиток), или null — указатель не над значками */
export function slotAt(x: number, y: number, tiles: Tile[]): number | null {
  for (let i = 0; i < tiles.length; i++) {
    const t = tiles[i]!;
    if (x >= t.left && x < t.left + t.width && y >= t.top && y < t.top + t.height) return i;
  }
  return null;
}

export function moved<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list];
  const [it] = next.splice(from, 1);
  if (it !== undefined) next.splice(Math.max(0, Math.min(next.length, to)), 0, it);
  return next;
}

/** указатель вышел за папку — значок хотят вынести на рабочий стол */
export function isOutside(x: number, y: number, w: number, h: number, margin = 12): boolean {
  return x < -margin || y < -margin || x > w + margin || y > h + margin;
}

// Подоконник 6.1.4: «Пуск» плитками — группы с заголовками, плитки разного размера, своя картинка
// и подпись у каждой, порядок перетаскиванием. Хранится отдельно от закреплённых («tiles»).
import { persistentRune } from "libs/ui/svelte/utils/PersistentRune.svelte.ts";

export type TileSize = "s" | "m" | "w" | "l";

export interface Tile {
  id: string;
  /** id программы, как у закреплённых: umid или путь в нижнем регистре */
  itemId: string;
  /** своя подпись ("" — имя программы) */
  label: string;
  /** картинка: "" (или "none" из ранней 6.1.4) — без картинки, значок программы из пака «Значки» на
   *  стеклянной плашке; "builtin" — картинка из набора Start11; иначе — путь к своему файлу */
  image: string;
  size: TileSize;
}

export interface TileGroup {
  id: string;
  name: string;
  tiles: Tile[];
}

const store = await persistentRune<TileGroup[]>("tiles", []);

const uid = () => crypto.randomUUID();

function update(fn: (groups: TileGroup[]) => TileGroup[]) {
  store.value = fn(structuredClone($state.snapshot(store.value) as TileGroup[]));
}

function findTile(groups: TileGroup[], tileId: string): [TileGroup, number] | null {
  for (const g of groups) {
    const i = g.tiles.findIndex((t) => t.id === tileId);
    if (i !== -1) return [g, i];
  }
  return null;
}

class TilesState {
  get groups(): TileGroup[] {
    return store.value;
  }

  hasItem(itemId: string): boolean {
    return store.value.some((g) => g.tiles.some((t) => t.itemId === itemId));
  }

  /** добавить программу в группу (по умолчанию — в первую; групп нет — создаётся «Мои плитки») */
  addItem(itemId: string, defaultGroupName: string, groupId?: string) {
    update((groups) => {
      let g = groupId ? groups.find((x) => x.id === groupId) : groups[0];
      if (!g) {
        g = { id: uid(), name: defaultGroupName, tiles: [] };
        groups.push(g);
      }
      if (!g.tiles.some((t) => t.itemId === itemId)) {
        g.tiles.push({ id: uid(), itemId, label: "", image: "", size: "m" });
      }
      return groups;
    });
  }

  /** группа из уже закреплённых программ — чтобы не собирать плитки с нуля */
  seed(itemIds: string[], name: string) {
    update((groups) => [
      ...groups,
      { id: uid(), name, tiles: itemIds.map((itemId) => ({ id: uid(), itemId, label: "", image: "", size: "m" })) },
    ]);
  }

  addGroup(name: string) {
    update((groups) => [...groups, { id: uid(), name, tiles: [] }]);
  }

  renameGroup(groupId: string, name: string) {
    update((groups) => groups.map((g) => (g.id === groupId ? { ...g, name } : g)));
  }

  removeGroup(groupId: string) {
    update((groups) => groups.filter((g) => g.id !== groupId));
  }

  moveGroup(groupId: string, delta: number) {
    update((groups) => {
      const i = groups.findIndex((g) => g.id === groupId);
      const j = i + delta;
      if (i === -1 || j < 0 || j >= groups.length) return groups;
      const [g] = groups.splice(i, 1);
      groups.splice(j, 0, g!);
      return groups;
    });
  }

  sortGroup(groupId: string, nameOf: (t: Tile) => string) {
    update((groups) =>
      groups.map((g) =>
        g.id === groupId ? { ...g, tiles: [...g.tiles].sort((a, b) => nameOf(a).localeCompare(nameOf(b))) } : g
      )
    );
  }

  patchTile(tileId: string, patch: Partial<Tile>) {
    update((groups) => {
      const f = findTile(groups, tileId);
      if (f) f[0].tiles[f[1]] = { ...f[0].tiles[f[1]]!, ...patch };
      return groups;
    });
  }

  removeTile(tileId: string) {
    update((groups) => {
      const f = findTile(groups, tileId);
      if (f) f[0].tiles.splice(f[1], 1);
      return groups;
    });
  }

  /** перетащили плитку: встать перед другой плиткой или в конец группы */
  moveTile(tileId: string, target: { beforeTileId?: string; groupId?: string }) {
    if (target.beforeTileId === tileId) return;
    update((groups) => {
      const f = findTile(groups, tileId);
      if (!f) return groups;
      const [tile] = f[0].tiles.splice(f[1], 1);
      if (!tile) return groups;
      if (target.beforeTileId) {
        const t = findTile(groups, target.beforeTileId);
        if (t) {
          t[0].tiles.splice(t[1], 0, tile);
          return groups;
        }
      }
      const g = groups.find((x) => x.id === target.groupId) ?? f[0];
      g.tiles.push(tile);
      return groups;
    });
  }
}

export const tilesState = new TilesState();

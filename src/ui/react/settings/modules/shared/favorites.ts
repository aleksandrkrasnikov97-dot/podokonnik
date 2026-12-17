// Подоконник 6.1.4: просили «избранное» для курсоров и значков — отмечаешь звёздочкой, и они собраны в одной вкладке.
// Хранится в папке данных окна настроек (data/seelen-settings/favorites.json) — попадает в резервную копию.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { signal } from "@preact/signals";

import { type Fav, type FavKind, type FavStore, parseStore, toggled } from "./favlist.ts";

export type { Fav, FavKind };

const FILE = "favorites.json";
const store = signal<FavStore>({});
let loading: Promise<void> | null = null;

export function loadFavorites(): Promise<void> {
  loading ??= invoke(SeelenCommand.ReadFile, { filename: FILE })
    .then((text) => {
      store.value = parseStore(text);
    })
    .catch(() => {});
  return loading;
}

export function favorites(kind: FavKind): Fav[] {
  return store.value[kind] ?? [];
}

export function isFavorite(kind: FavKind, id: string): boolean {
  return favorites(kind).some((f) => f.id === id);
}

export function toggleFavorite(kind: FavKind, fav: Fav) {
  store.value = { ...store.value, [kind]: toggled(favorites(kind), fav) };
  invoke(SeelenCommand.WriteFile, { filename: FILE, content: JSON.stringify(store.value) }).catch(() => {});
}

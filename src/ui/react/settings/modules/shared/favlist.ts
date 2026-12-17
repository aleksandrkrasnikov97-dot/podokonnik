// Подоконник 6.1.4: «избранное» для курсоров и значков — чистая часть (проверяется тестом без интерфейса).

/** что запоминаем о наборе: для своих — только id (остальное берём из каталога), для наборов из интернета —
 *  ещё название, автора и адреса картинок, чтобы показать их без загрузки каталога */
export interface Fav {
  id: string;
  name?: string;
  sub?: string;
  pics?: string[];
}

export type FavKind = "cursors" | "icons";
export type FavStore = Partial<Record<FavKind, Fav[]>>;

/** добавить в начало или убрать, если уже есть */
export function toggled(list: Fav[], fav: Fav): Fav[] {
  return list.some((f) => f.id === fav.id) ? list.filter((f) => f.id !== fav.id) : [fav, ...list];
}

const str = (v: unknown, max: number) => (typeof v === "string" && v.length <= max ? v : undefined);

/** файл мог испортиться или прийти из чужой копии настроек — берём только то, что похоже на избранное */
export function parseStore(text: string): FavStore {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return {};
  }
  const out: FavStore = {};
  if (!raw || typeof raw !== "object") return out;
  for (const kind of ["cursors", "icons"] as const) {
    const list = (raw as Record<string, unknown>)[kind];
    if (!Array.isArray(list)) continue;
    const seen = new Set<string>();
    out[kind] = list.flatMap((f): Fav[] => {
      const id = str(f?.id, 200);
      if (!id || seen.has(id)) return [];
      seen.add(id);
      const pics = Array.isArray(f.pics)
        ? f.pics.filter((p: unknown): p is string => typeof p === "string" && /^https:\/\//.test(p)).slice(0, 3)
        : undefined;
      return [{ id, name: str(f.name, 200), sub: str(f.sub, 200), pics }];
    }).slice(0, 500);
  }
  return out;
}

// Подоконник: «Живые обои» как в 5.x — встроенные видео, каталог с сайта, обои сообщества и свои.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { PhysicalMonitor, PodokonnikWallSettings, Wallpaper, WallpaperId } from "@seelen-ui/lib/types";
import { computed, signal } from "@preact/signals";

import { settings } from "../../state/mod.ts";
import { wallpapers } from "../../state/resources.ts";

export const SITE = "https://aleksandrkrasnikov97-dot.github.io";
export const CATALOG_URL = `${SITE}/podokonnik/catalog/catalog.json`;
export const COMM_API = "https://podokonnik.aleksandrkrasnikov97.workers.dev";
export const COMM_SPARE = "https://raw.githubusercontent.com/aleksandrkrasnikov97-dot/podokonnik/community/community.json";
/** та же подборка, что пишет фон (src/background/podokonnik/wallpapers.rs) */
export const COLLECTION_ID = "0f0d0c0b-5dc1-4a6e-9d2a-706f646f6b6e";
const WALL = "@seelen/wallpaper-manager";

export type Source = "builtin" | "catalog" | "community" | "mine";

export interface WpItem {
  key: string;
  source: Source;
  id: string;
  title: string;
  author: string;
  license?: string;
  season?: number;
  thumb?: string;
  url?: string;
  size?: number;
  kind?: string;
  downloads?: number;
  features?: string[];
  /** выложил создатель Подоконника */
  official?: boolean;
  /** уже установленные обои */
  installed?: Wallpaper;
}

// ---------- встроенные видео 5.x (Викисклад, свободные лицензии)
const WM = "https://upload.wikimedia.org/wikipedia/commons/";
const TH = WM + "thumb/";
const tr = (p: string, size: number) => ({ url: WM + "transcoded/" + p + "/" + p.split("/").pop() + ".1080p.vp9.webm", size });
const B: [string, number, string, number, string, string, string?][] = [
  ["Снегопад в сосновом лесу", 0, "5/56/Snow_falling_in_Charlton_MA_2025-12-14.webm", 11371854, "Peter Cooper Jr.", "CC0"],
  ["Снег за окном", 0, "f/f3/Snow_falling_in_Tuntorp.webm", 6805243, "W.carter", "CC BY-SA 4.0"],
  ["Заснеженный каньон", 0, "e/e3/Fresh_Powder_coats_the_forests_of_Gallagher%27s_Canyon%2C_British_Columbia.webm", 19155400, "Extemporalist", "CC0"],
  ["Сакура в парке", 1, "1/12/JP_Park_Sakura_C_20180330.webm", 9032180, "Stefan Lins", "CC BY 3.0"],
  ["Сакура у реки", 1, "c/c7/Cherry_blossoms_near_Sengawa_Toho_Studio.webm", 5924107, "Kirin7739", "CC BY-SA 4.0"],
  ["Весенний снег и сакура", 1, "e/ec/Snow_with_Blossom_20200329.webm", 39458905, "Osumi Akari", "CC BY-SA 4.0"],
  ["Ромашки на ветру", 2, "1/15/Calmly_waving_grass_and_flowers.ogv", 6076001, "Pixelmaniac pictures", "Общественное достояние"],
  ["Солнечный луг", 2, "9/96/Wind_blowing_into_grass_and_plants_on_a_sunny_day_2024-05-09.webm", 18860594, "GolhaMedia", "CC BY-SA 4.0"],
  ["Морские волны", 2, "2/29/Sunny_waves_at_Cattle_Point_%2840789227201%29.webm", 7984075, "BLM Oregon & Washington", "Общественное достояние"],
  ["Бабочки на бархатцах", 2, "0/0e/Peacock_butterflies_on_blooming_orange_marigold_flowers.webm", 1369845, "Andrew Siwiec", "CC BY 4.0", "direct"],
  ["Листопад", 3, "f/f9/Falling_autumn_leaves.webm", 5139073, "The Nature Box; фон: saihanul (Seongho Kwon)", "CC BY-SA 3.0"],
  ["Осень в Канагаве", 3, "4/4e/Autumnleavesfalling-kanagawa-2022Dec5.webm", 8948121, "Nesnad", "CC BY-SA 4.0"],
  ["Осенняя река", 3, "c/c9/Little_Applegate_River_%2850982975823%29.webm", 15294126, "BLM Oregon & Washington", "Общественное достояние"],
];
export const BUILTIN: WpItem[] = B.map(([title, season, p, size, author, license, direct], i) => ({
  key: `builtin:b${i}`,
  source: "builtin",
  id: `b${i}`,
  title,
  season,
  author,
  license,
  kind: "video",
  ...(direct ? { url: WM + p, size } : tr(p, size)),
  thumb: `${TH}${p}/330px--${p.split("/").pop()}.jpg`,
}));

/** тот же id ресурса, что делает фон: `@user/pk-<bi|cat|comm>-<id>` */
export function resourceId(source: Source, id: string) {
  const clean = id.replace(/[^a-zA-Z0-9]/g, "").slice(0, 40).toLowerCase();
  const s = source === "community" ? "comm" : source === "builtin" ? "bi" : "cat";
  return `@user/pk-${s}-${clean}`;
}

// ---------- каталог с сайта
export const catalog = signal<WpItem[] | null>(null);
export const catalogError = signal(false);
export async function loadCatalog() {
  if (catalog.value) return;
  catalogError.value = false;
  try {
    const r = await fetch(CATALOG_URL, { cache: "no-store" });
    const j = await r.json();
    catalog.value = (j.items ?? []).map((c: any) => ({
      key: `catalog:${c.id}`,
      source: "catalog",
      id: String(c.id),
      title: String(c.title ?? c.id),
      author: String(c.author ?? ""),
      license: c.license,
      season: typeof c.season === "number" ? c.season : undefined,
      thumb: c.thumb,
      url: String(c.path ?? "").startsWith("http") ? c.path : SITE + c.path,
      size: c.size,
      kind: c.kind,
      features: c.features,
    }));
  } catch {
    catalogError.value = true;
  }
}

// ---------- сообщество
export const community = signal({
  items: [] as WpItem[],
  total: 0,
  sort: "new" as "new" | "top",
  q: "",
  loading: false,
  loaded: false,
  error: false,
  spare: false,
});

export const commItem = (c: any): WpItem => ({
  key: `community:${c.id}`,
  source: "community",
  id: String(c.id),
  title: String(c.title ?? ""),
  author: String(c.author ?? ""),
  thumb: c.preview,
  url: c.file,
  size: c.size,
  kind: c.kind,
  downloads: c.downloads,
  official: !!c.official,
});

export async function loadCommunity(more = false) {
  const st = community.value;
  if (st.loading) return;
  community.value = { ...st, loading: true, error: false, items: more ? st.items : [] };
  const offset = more ? st.items.length : 0;
  const qs = new URLSearchParams({ sort: st.sort, q: st.q, offset: String(offset), limit: "48" });
  try {
    const r = await fetch(`${COMM_API}/api/list?${qs}`, { cache: "no-store" });
    if (!r.ok) throw new Error(String(r.status));
    const j = await r.json();
    const items = (j.items ?? []).map(commItem);
    community.value = {
      ...community.value,
      items: more ? [...community.value.items, ...items] : items,
      total: j.total ?? 0,
      spare: false,
    };
  } catch {
    // сервер недоступен — запасной список с GitHub (без поиска на сервере и жалоб)
    try {
      const r = await fetch(COMM_SPARE, { cache: "no-store" });
      const j = await r.json();
      let items: WpItem[] = (j.items ?? []).map(commItem);
      const q = st.q.toLowerCase();
      if (q) items = items.filter((x) => (x.title + " " + x.author).toLowerCase().includes(q));
      if (st.sort === "top") items = items.slice().sort((a, b) => (b.downloads ?? 0) - (a.downloads ?? 0));
      community.value = { ...community.value, items, total: items.length, spare: true };
    } catch {
      community.value = { ...community.value, error: true };
    }
  } finally {
    community.value = { ...community.value, loading: false, loaded: true };
  }
}

export function setCommunityQuery(patch: { q?: string; sort?: "new" | "top" }) {
  community.value = { ...community.value, ...patch };
  loadCommunity();
}

export async function reportCommunity(id: string, reason: string) {
  const r = await fetch(`${COMM_API}/api/report/${encodeURIComponent(id)}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ reason }),
  });
  if (!r.ok) throw new Error(String(r.status));
}

// ---------- установка и выбор
export const progress = signal<Record<string, "loading" | "error">>({});

export async function installAndApply(item: WpItem) {
  if (item.installed) {
    await applyWallpaper(item.installed.id);
    return;
  }
  if (!item.url || progress.value[item.key] === "loading") return;
  progress.value = { ...progress.value, [item.key]: "loading" };
  try {
    if (item.source === "community" && !community.value.spare) {
      fetch(`${COMM_API}/api/dl/${encodeURIComponent(item.id)}`, { method: "POST" }).catch(() => {});
    }
    const id = await invoke(SeelenCommand.PodokonnikInstallWallpaper, {
      item: {
        id: item.id,
        source: item.source,
        url: item.url,
        title: item.title,
        author: item.author,
        thumb: item.thumb ?? null,
      },
    });
    const { [item.key]: _, ...rest } = progress.value;
    progress.value = rest;
    await applyWallpaper(id);
  } catch (e) {
    console.error(e);
    progress.value = { ...progress.value, [item.key]: "error" };
  }
}

// ---------- Подоконник 6.0.9: свои обои на каждом мониторе
/** куда ставить обои: "" — на все мониторы, иначе номер монитора */
export const wpTarget = signal<string>("");
export const monitors = signal<PhysicalMonitor[]>([]);
export async function loadMonitors() {
  try {
    const list = await invoke(SeelenCommand.SystemGetMonitors);
    monitors.value = [...list].sort((a, b) => Number(b.isPrimary) - Number(a.isPrimary) || a.rect.left - b.rect.left);
    if (wpTarget.value && !monitors.value.some((m) => m.id === wpTarget.value)) wpTarget.value = "";
  } catch {
    monitors.value = [];
  }
}

export async function applyWallpaper(id: string) {
  if (wpTarget.value) {
    await invoke(SeelenCommand.PodokonnikApplyWallpaperOn, { id, monitor: wpTarget.value });
  } else {
    await invoke(SeelenCommand.PodokonnikApplyWallpaper, { id });
  }
}

/** у монитора свои обои (не как на всех) */
export function monitorOwnCollection(mid: string): string | null {
  return (settings.value.monitorsV3 as Record<string, { wallpaperCollection?: string | null }>)[mid]?.wallpaperCollection ??
    null;
}

/** монитор снова показывает те же обои, что и все */
export function resetMonitorWallpaper(mid: string) {
  const all = settings.value.monitorsV3 as Record<string, any>;
  if (!all[mid]) return;
  settings.value = {
    ...settings.value,
    monitorsV3: { ...all, [mid]: { ...all[mid], wallpaperCollection: null } },
  };
}

// ---------- избранное (только в этом окне, как удобство)
const FAV_KEY = "pk-wp-fav";
function readFav(): string[] {
  try {
    return JSON.parse(localStorage.getItem(FAV_KEY) ?? "[]");
  } catch {
    return [];
  }
}
export const favorites = signal<string[]>(readFav());
export function toggleFavorite(key: string) {
  const set = new Set(favorites.value);
  set.has(key) ? set.delete(key) : set.add(key);
  favorites.value = [...set];
  try {
    localStorage.setItem(FAV_KEY, JSON.stringify(favorites.value));
  } catch {
    // ничего
  }
}

// ---------- что сейчас на столе
export const wallConfig = computed(() => settings.value.byWidget[WALL]);

export const currentWallpaper = computed<Wallpaper | null>(() => {
  const cfg = wallConfig.value;
  if (!cfg?.enabled) return null;
  const own = wpTarget.value ? monitorOwnCollection(wpTarget.value) : null;
  const col = settings.value.wallpaperCollections.find((c) => c.id === (own ?? cfg.defaultCollection));
  const first = col?.wallpapers[0];
  return wallpapers.value.find((w) => w.id === first) ?? null;
});

export function patchWall(patch: Record<string, unknown>) {
  settings.value = {
    ...settings.value,
    byWidget: { ...settings.value.byWidget, [WALL]: { ...settings.value.byWidget[WALL], ...patch } },
  };
}

/** «Менять обои сами»: 0 — нет (в подборке только текущие), иначе — все (или избранные) по кругу */
export const rotation = computed(() => {
  const cfg = wallConfig.value;
  const col = settings.value.wallpaperCollections.find((c) => c.id === COLLECTION_ID);
  if (!cfg || cfg.defaultCollection !== COLLECTION_ID || !col || col.wallpapers.length < 2) return 0;
  return cfg.interval;
});

export function setRotation(seconds: number, pool: string[]) {
  const cur = currentWallpaper.value?.id;
  const ids = seconds === 0 ? (cur ? [cur] : []) : [...new Set([...(cur ? [cur] : []), ...pool])];
  const others = settings.value.wallpaperCollections.filter((c) => c.id !== COLLECTION_ID);
  settings.value = {
    ...settings.value,
    wallpaperCollections: [...others, { id: COLLECTION_ID, name: "Подоконник", wallpapers: ids as WallpaperId[], hidden: false }],
    byWidget: {
      ...settings.value.byWidget,
      [WALL]: {
        ...settings.value.byWidget[WALL],
        defaultCollection: COLLECTION_ID,
        ...(seconds ? { interval: seconds } : {}),
      },
    },
  };
}

export function nextWallpaper() {
  return invoke(SeelenCommand.WallpaperNext);
}

/** время года сейчас: 0 зима … 3 осень */
export function seasonNow() {
  const m = new Date().getMonth();
  return m === 11 || m < 2 ? 0 : m < 5 ? 1 : m < 8 ? 2 : 3;
}

export function mb(n?: number) {
  if (!n) return "";
  if (n < 1048576) return Math.max(1, Math.round(n / 1024)) + " КБ";
  return (n / 1048576).toFixed(n < 10485760 ? 1 : 0).replace(/\.0$/, "") + " МБ";
}

// ---------- обои по временам года (настройки фона Подоконника, сохраняются сразу)
export const wallSeasons = signal<PodokonnikWallSettings | null>(null);
export async function loadWallSeasons() {
  wallSeasons.value = await invoke(SeelenCommand.PodokonnikGetWall);
}
export async function patchWallSeasons(patch: Partial<PodokonnikWallSettings>) {
  if (!wallSeasons.value) return;
  const next = { ...wallSeasons.value, ...patch };
  wallSeasons.value = next;
  await invoke(SeelenCommand.PodokonnikSetWall, { settings: next });
}

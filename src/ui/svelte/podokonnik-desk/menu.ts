// Меню по правой кнопке — как у виджетов macOS: на самом виджете нет кнопок, всё здесь.
// Размер, масштаб, оформление, прозрачность и шрифт меняются прямо на рабочем столе, без настроек.
import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type { ContextMenuItem } from "@seelen-ui/lib/types";
import { deskState, type DeskItem, type DeskSize } from "./state.svelte.ts";
import { tr } from "./i18n.ts";

const EVENT = "podokonnik-desk::menu";
const identifier = crypto.randomUUID();
// у каждого подменю свой UUID: фон разбирает идентификатор как UUID, и «uuid-size» ломал подменю
// (ошибка «UUID parsing failed» в логе — подменю «Размер», «Оформление» и др. не открывались)
const subIds = new Map<string, string>();
function subId(id: string): string {
  let v = subIds.get(id);
  if (!v) {
    v = crypto.randomUUID();
    subIds.set(id, v);
  }
  return v;
}

const STYLES: DeskItem["style"][] = ["glass", "night", "ocean", "light"];
const ZOOMS = [75, 100, 125, 150];
const OPACITIES = [100, 85, 70, 55, 40];
const FONTS = ["", "strict", "mono", "serif", "hand"];
const TEXT_SCALES = [85, 100, 115, 130];
const WEIGHTS = ["light", "", "bold"];

Widget.self.webview.listen(EVENT, ({ payload }) => {
  const { key } = payload as { key: string };
  const [what, value = ""] = key.split(":");
  const it = deskState.item;
  if (!it) return;
  switch (what) {
    case "lock":
      deskState.patch({ locked: !it.locked });
      break;
    case "size":
      deskState.setSize(value as DeskSize);
      break;
    case "zoom":
      deskState.setZoom(Number(value));
      break;
    case "variant":
      deskState.patch({ variant: value });
      break;
    case "style":
      deskState.patch({ style: value as DeskItem["style"] });
      break;
    case "style-all":
      invoke(SeelenCommand.PodokonnikDeskStyleAll, { patch: { ...it } as never }).catch(console.error);
      break;
    case "sort":
      invoke(SeelenCommand.PodokonnikDeskSort).catch(console.error);
      break;
    case "unsort":
      invoke(SeelenCommand.PodokonnikDeskUnsort).catch(console.error);
      break;
    case "blur":
      deskState.patch({ blur: !(it.blur !== false) });
      break;
    case "opacity":
      deskState.patch({ opacity: Number(value) });
      break;
    case "font":
      deskState.patch({ font: value });
      break;
    case "ts":
      deskState.patch({ textScale: Number(value) });
      break;
    case "weight":
      deskState.patch({ weight: value });
      break;
    case "settings":
      invoke(SeelenCommand.PodokonnikDeskSettings, { id: it.id }).catch(console.error);
      break;
    case "remove":
      invoke(SeelenCommand.PodokonnikDeskRemove, { id: it.id }).catch(console.error);
      break;
  }
});

function item(key: string, label: string, icon: string, extra: Partial<ContextMenuItem & { type: "Item" }> = {}) {
  return { type: "Item", key, label, icon, callbackEvent: EVENT, ...extra } as ContextMenuItem;
}

function submenu(id: string, label: string, icon: string, items: ContextMenuItem[]): ContextMenuItem {
  return { type: "Submenu", identifier: subId(id), icon, label, items } as ContextMenuItem;
}

const SEP = { type: "Separator" } as ContextMenuItem;

export function openMenu() {
  const it = deskState.item;
  if (!it) return;

  const items: ContextMenuItem[] = [];

  if (it.kind === "clock" || it.kind === "calendar") {
    const variants = it.kind === "clock" ? ["digital", "analog"] : ["month", "date"];
    for (const v of variants) {
      items.push(
        item(`variant:${v}`, tr(`v_${v}` as never), "TbLayoutGrid", { checked: (it.variant || variants[0]) === v }),
      );
    }
    items.push(SEP);
  }

  const zoom = it.zoom || 100;
  items.push(
    submenu("size", tr("size"), "TbArrowsMaximize", [
      ...(["s", "m", "l"] as DeskSize[]).map((s) =>
        item(`size:${s}`, tr(`size_${s}` as never), "TbSquare", { checked: it.size === s })
      ),
      SEP,
      ...ZOOMS.map((z) => item(`zoom:${z}`, `${tr("zoom")} ${z}%`, "TbZoomIn", { checked: zoom === z })),
    ]),
  );

  items.push(
    submenu("style", tr("style"), "TbPalette", [
      ...STYLES.map((s) => item(`style:${s}`, tr(`st_${s}` as never), "TbCircle", { checked: it.style === s })),
      ...(it.style === "glass" ? [SEP, item("blur", tr("blur"), "TbBlur", { checked: it.blur !== false })] : []),
      SEP,
      item("style-all", tr("style_all"), "TbChecks"),
    ]),
  );

  const op = it.opacity || 100;
  items.push(
    submenu(
      "opacity",
      tr("opacity"),
      "TbContrast",
      OPACITIES.map((o) => item(`opacity:${o}`, `${o}%`, "TbCircleHalf", { checked: op === o })),
    ),
  );

  const ts = it.textScale || 100;
  items.push(
    submenu("text", tr("text"), "TbTypography", [
      ...FONTS.map((f) =>
        item(`font:${f}`, tr(`f_${f || "system"}` as never), "TbLetterA", { checked: (it.font || "") === f })
      ),
      SEP,
      ...TEXT_SCALES.map((s) => item(`ts:${s}`, tr(`ts_${s}` as never), "TbTextSize", { checked: ts === s })),
      SEP,
      ...WEIGHTS.map((w) =>
        item(`weight:${w}`, tr(`w_${w || "normal"}` as never), "TbBold", { checked: (it.weight || "") === w })
      ),
    ]),
  );

  items.push(SEP);
  items.push(item("sort", tr("sort"), "TbFolders"));
  if (it.sorted) items.push(item("unsort", tr("unsort"), "TbArrowBackUp"));
  items.push(SEP);
  items.push(item("lock", tr("lock"), "TbLock", { checked: it.locked }));
  items.push(SEP);
  items.push(item("settings", tr("settings"), "TbSettings"));
  items.push(item("remove", tr("remove"), "TbTrash", { danger: true }));

  invoke(SeelenCommand.TriggerContextMenu, { menu: { identifier, items }, forwardTo: null }).catch(console.error);
}

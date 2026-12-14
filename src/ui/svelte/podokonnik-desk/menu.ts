// Меню по правой кнопке — как у виджетов macOS: на самом виджете нет кнопок, всё здесь.
import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type { ContextMenuItem } from "@seelen-ui/lib/types";
import { deskState, type DeskItem, type DeskSize } from "./state.svelte.ts";
import { tr } from "./i18n.ts";

const EVENT = "podokonnik-desk::menu";
const identifier = crypto.randomUUID();

const STYLES: DeskItem["style"][] = ["glass", "night", "ocean", "light"];

Widget.self.webview.listen(EVENT, ({ payload }) => {
  const { key } = payload as { key: string };
  const [what, value] = key.split(":");
  switch (what) {
    case "lock":
      deskState.patch({ locked: !deskState.item?.locked });
      break;
    case "size":
      deskState.setSize(value as DeskSize);
      break;
    case "variant":
      deskState.patch({ variant: value });
      break;
    case "style":
      deskState.patch({ style: value as DeskItem["style"] });
      break;
    case "settings":
      invoke(SeelenCommand.PodokonnikDeskSettings, { id: deskState.item?.id ?? null }).catch(console.error);
      break;
    case "remove":
      if (deskState.item) invoke(SeelenCommand.PodokonnikDeskRemove, { id: deskState.item.id }).catch(console.error);
      break;
  }
});

function item(key: string, label: string, icon: string, extra: Partial<ContextMenuItem & { type: "Item" }> = {}) {
  return { type: "Item", key, label, icon, callbackEvent: EVENT, ...extra } as ContextMenuItem;
}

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
    items.push({ type: "Separator" });
  }

  items.push({
    type: "Submenu",
    identifier: `${identifier}-size`,
    icon: "TbArrowsMaximize",
    label: tr("size"),
    items: (["s", "m", "l"] as DeskSize[]).map((s) => item(`size:${s}`, tr(`size_${s}` as never), "TbSquare", { checked: it.size === s })),
  });
  items.push({
    type: "Submenu",
    identifier: `${identifier}-style`,
    icon: "TbPalette",
    label: tr("style"),
    items: STYLES.map((s) => item(`style:${s}`, tr(`st_${s}` as never), "TbCircle", { checked: it.style === s })),
  });
  items.push(item("lock", tr("lock"), "TbLock", { checked: it.locked }));
  items.push({ type: "Separator" });
  items.push(item("settings", tr("settings"), "TbSettings"));
  items.push(item("remove", tr("remove"), "TbTrash", { danger: true }));

  invoke(SeelenCommand.TriggerContextMenu, { menu: { identifier, items }, forwardTo: null }).catch(console.error);
}

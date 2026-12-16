import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type { ContextMenu, ContextMenuCallbackPayload, StartMenuItem, WidgetId } from "@seelen-ui/lib/types";
import { type FavFolderItem, globalState } from "../state/mod.svelte";
import { iconPackManager } from "libs/ui/svelte/components/Icon/common.svelte";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { get } from "svelte/store";
import { t as tStore } from "../i18n";
import { type Tile, type TileSize, tilesState } from "../state/tiles.svelte";

export const CONTEXT_MENU_ID = crypto.randomUUID();
export const CONTEXT_MENU_CALLBACK_EVENT = "apps_menu::context_menu_action";

export const FOLDER_CONTEXT_MENU_ID = crypto.randomUUID();
const FOLDER_CONTEXT_MENU_CALLBACK_EVENT = "apps_menu::folder_context_menu_action";

Widget.self.webview.listen<ContextMenuCallbackPayload>(
  CONTEXT_MENU_CALLBACK_EVENT,
  ({ payload }) => {
    const { key, meta } = payload;
    const item = (meta as any).item as StartMenuItem;

    if (key === "pin") {
      globalState.togglePin(item);
    } else if (key === "open_file_location") {
      Widget.self.hide();
      invoke(SeelenCommand.SelectFileOnExplorer, { path: item.path });
    } else if (key === "pin_to_dock") {
      // the dock listens to SeelenEvent.WegAddItem over the events channel, a tauri emit
      // from here never reaches it, so the backend emits it.
      invoke(SeelenCommand.WegPinItem, { path: item.path, umid: item.umid });
    } else if (key === "run_as_admin") {
      Widget.self.hide();
      const program = item.umid ? `shell:AppsFolder\\${item.umid}` : item.path;
      invoke(SeelenCommand.Run, { program, args: null, workingDir: null, elevated: true });
    } else if (key === "uninstall") {
      // Same as the native start menu for desktop apps: open the list of
      // installed apps, where the user uninstalls it with Windows' own flow.
      Widget.self.hide();
      invoke(SeelenCommand.OpenFile, { path: "ms-settings:appsfeatures" });
    } else if (key === "add_tile") {
      // Подоконник 6.1.4: плитки «Пуска»
      tilesState.addItem(globalState.getItemId(item), get(tStore)("tiles.my_tiles"));
    } else if (key === "edit_icon") {
      const entry = iconPackManager.value.getIconEntry({
        path: item.path,
        umid: item.umid ?? null,
      });
      invoke(SeelenCommand.TriggerWidget, {
        payload: {
          id: "@seelen/icon-editor" as WidgetId,
          customArgs: { entry },
        },
      });
    }
  },
);

Widget.self.webview.listen<ContextMenuCallbackPayload>(
  FOLDER_CONTEXT_MENU_CALLBACK_EVENT,
  ({ payload }) => {
    const { key, meta } = payload;
    const folderId = (meta as any).folderId as string;

    if (key === "disband") {
      globalState.disbandFolder(folderId);
    }
  },
);

export function getFolderContextMenu(
  folder: FavFolderItem,
  t: (key: string) => string,
): ContextMenu {
  return {
    identifier: FOLDER_CONTEXT_MENU_ID,
    meta: { folderId: folder.itemId },
    items: [
      {
        type: "Item",
        key: "disband",
        label: t("disband"),
        icon: "GiExpand",
        callbackEvent: FOLDER_CONTEXT_MENU_CALLBACK_EVENT,
      },
    ],
  };
}

export function getItemContextMenu(item: StartMenuItem, t: (key: string) => string): ContextMenu {
  const isPinned = globalState.isPinned(item);
  const umid = item.umid;
  const path = item.path.toLowerCase();

  const isApp = !!umid || path.endsWith(".exe") || path.endsWith(".lnk");

  const items: ContextMenu["items"] = [
    {
      type: "Item",
      key: "pin",
      label: isPinned ? t("unpin") : t("pin"),
      icon: isPinned ? "TbPinnedOff" : "TbPin",
      callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
    },
    { type: "Separator" },
    {
      type: "Item",
      key: "pin_to_dock",
      label: t("pin_to_dock"),
      icon: "RiPushpinLine",
      callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
    },
  ];

  if (path) {
    items.push({
      type: "Item" as const,
      key: "open_file_location",
      label: t("open_file_location"),
      icon: "MdOutlineMyLocation",
      callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
    });
  }

  if (isApp) {
    items.push(
      {
        type: "Item",
        key: "run_as_admin",
        label: t("run_as_admin"),
        icon: "MdOutlineAdminPanelSettings",
        callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
      },
      { type: "Separator" },
      // only apps can be uninstalled, not documents found by the search
      {
        type: "Item",
        key: "uninstall",
        label: t("uninstall"),
        icon: "FaRegTrashAlt",
        callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
      },
      { type: "Separator" },
    );
  }

  items.push({
    type: "Item",
    key: "add_tile",
    label: t("tiles.add"),
    icon: "TbLayoutDashboard",
    callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
  });

  items.push({
    type: "Item",
    key: "edit_icon",
    label: t("edit_icon"),
    icon: "RiEditBoxLine",
    callbackEvent: CONTEXT_MENU_CALLBACK_EVENT,
  });

  return {
    identifier: CONTEXT_MENU_ID,
    meta: { item },
    items,
  };
}

// ── Подоконник 6.1.4: меню плитки и группы ───────────────────────────────────────────────

export const TILE_MENU_ID = crypto.randomUUID();
/** подменю «Размер» — отдельный UUID (фон разбирает идентификатор подменю как UUID) */
const TILE_SIZE_MENU_ID = crypto.randomUUID();
const TILE_MENU_EVENT = "apps_menu::tile_menu_action";
export const GROUP_MENU_ID = crypto.randomUUID();
const GROUP_MENU_EVENT = "apps_menu::group_menu_action";

/** плитка, у которой сейчас редактируют подпись (TilesView показывает на ней поле ввода) */
export const tileEditing = $state<{ id: string | null }>({ id: null });

Widget.self.webview.listen<ContextMenuCallbackPayload>(TILE_MENU_EVENT, async ({ payload }) => {
  const { key, meta } = payload;
  const tileId = (meta as any).tileId as string;
  const [what, value] = key.split(":");
  switch (what) {
    case "size":
      tilesState.patchTile(tileId, { size: value as TileSize });
      break;
    case "image": {
      // окно выбора файла заберёт фокус и «Пуск» закроется — картинка сохранится и будет видна при следующем открытии
      const file = await openDialog({
        multiple: false,
        directory: false,
        filters: [{ name: "Image", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }],
      }).catch(() => null);
      if (typeof file === "string" && file) tilesState.patchTile(tileId, { image: file });
      break;
    }
    case "image_reset":
      tilesState.patchTile(tileId, { image: "" });
      break;
    case "image_default":
      tilesState.patchTile(tileId, { image: "builtin" });
      break;
    case "rename":
      tileEditing.id = tileId;
      break;
    case "label_reset":
      tilesState.patchTile(tileId, { label: "" });
      break;
    case "remove":
      tilesState.removeTile(tileId);
      break;
  }
});

Widget.self.webview.listen<ContextMenuCallbackPayload>(GROUP_MENU_EVENT, ({ payload }) => {
  const { key, meta } = payload;
  const groupId = (meta as any).groupId as string;
  switch (key) {
    case "sort":
      tilesState.sortGroup(groupId, (tile) => tile.label || globalState.getMenuItem(tile.itemId)?.display_name || "");
      break;
    case "left":
      tilesState.moveGroup(groupId, -1);
      break;
    case "right":
      tilesState.moveGroup(groupId, 1);
      break;
    case "remove":
      tilesState.removeGroup(groupId);
      break;
  }
});

export function getTileContextMenu(
  tile: Tile,
  t: (key: string) => string,
  hasPicture: boolean,
  hasBuiltin: boolean,
): ContextMenu {
  const ev = TILE_MENU_EVENT;
  const sizes: TileSize[] = ["s", "m", "w", "l"];
  const items: ContextMenu["items"] = [
    {
      type: "Submenu",
      identifier: TILE_SIZE_MENU_ID,
      label: t("tiles.size"),
      icon: "TbArrowsMaximize",
      items: sizes.map((s) => ({
        type: "Item" as const,
        key: `size:${s}`,
        label: t(`tiles.size_${s}`),
        icon: "TbSquare",
        checked: tile.size === s,
        callbackEvent: ev,
      })),
    } as any,
    { type: "Item", key: "image", label: t("tiles.image"), icon: "TbPhoto", callbackEvent: ev },
  ];
  if (hasBuiltin && tile.image !== "builtin") {
    items.push({ type: "Item", key: "image_default", label: t("tiles.image_default"), icon: "TbPhotoStar", callbackEvent: ev });
  }
  if (hasPicture) {
    items.push({ type: "Item", key: "image_reset", label: t("tiles.image_reset"), icon: "TbPhotoOff", callbackEvent: ev });
  }
  items.push({ type: "Item", key: "rename", label: t("tiles.rename"), icon: "TbCursorText", callbackEvent: ev });
  if (tile.label) {
    items.push({ type: "Item", key: "label_reset", label: t("tiles.label_reset"), icon: "TbRestore", callbackEvent: ev });
  }
  items.push(
    { type: "Separator" },
    { type: "Item", key: "remove", label: t("tiles.remove"), icon: "TbTrash", callbackEvent: ev },
  );
  return { identifier: TILE_MENU_ID, meta: { tileId: tile.id }, items };
}

export function getGroupContextMenu(groupId: string, index: number, count: number, t: (key: string) => string): ContextMenu {
  const ev = GROUP_MENU_EVENT;
  const items: ContextMenu["items"] = [
    { type: "Item", key: "sort", label: t("tiles.sort"), icon: "TbSortAZ", callbackEvent: ev },
  ];
  if (index > 0) items.push({ type: "Item", key: "left", label: t("tiles.move_left"), icon: "TbArrowLeft", callbackEvent: ev });
  if (index < count - 1) {
    items.push({ type: "Item", key: "right", label: t("tiles.move_right"), icon: "TbArrowRight", callbackEvent: ev });
  }
  items.push(
    { type: "Separator" },
    { type: "Item", key: "remove", label: t("tiles.remove_group"), icon: "TbTrash", callbackEvent: ev },
  );
  return { identifier: GROUP_MENU_ID, meta: { groupId }, items };
}

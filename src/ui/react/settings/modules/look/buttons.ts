// Подоконник 6.1.4: «Часы и кнопки — на верхней панели или на доке».
// Чистая логика: по текущему составу дока и панели собрать новый. Записывает и рассылает программа
// (PodokonnikApplyPanelItems), окна дока и панели перечитывают состав сами.
import type { PluginId, ToolbarItem2, ToolbarState, WegItem, WegItems } from "@seelen-ui/lib/types";

/** кнопки на доке — в этом порядке, справа, как в углу панели задач Windows */
export const DOCK_BUTTONS = [
  "@podokonnik/weg-tray",
  "@podokonnik/weg-lang",
  "@podokonnik/weg-system",
  "@podokonnik/weg-notifications",
  "@podokonnik/weg-clock",
] as PluginId[];

/** то же на верхней панели: трей, язык, Bluetooth, сеть, звук, батарея, уведомления, быстрые настройки */
export const BAR_BUTTONS = [
  "@seelen/tb-system-tray",
  "@seelen/tb-keyboard-selector",
  "@seelen/tb-bluetooth-popup",
  "@seelen/tb-network-popup",
  "@seelen/tb-media-popup",
  "@default/power",
  "@seelen/tb-notifications",
  "@seelen/tb-quick-settings",
] as PluginId[];

/** дата и время на панели — посередине */
export const BAR_DATE = "@seelen/tb-calendar-popup" as PluginId;

/** порядок правой части панели по умолчанию — по нему возвращаем кнопки на свои места */
const BAR_RIGHT_ORDER: string[] = [
  "@seelen/tb-system-tray",
  "@seelen/tb-keyboard-selector",
  "@seelen/tb-bluetooth-popup",
  "@seelen/tb-network-popup",
  "@seelen/tb-media-popup",
  "@default/power",
  "@seelen/tb-notifications",
  "@seelen/tb-power-menu",
  "@podokonnik/vpn",
  "@seelen/tb-quick-settings",
  "@default/focused-app-title",
];

type Place = "bar" | "dock";

function isDockButton(i: WegItem): boolean {
  return i.type === "Plugin" && DOCK_BUTTONS.includes(i.plugin);
}

function isBarButton(i: ToolbarItem2): boolean {
  return typeof i === "string" && (BAR_BUTTONS.includes(i as PluginId) || i === BAR_DATE);
}

/** где сейчас кнопки: на доке, если там стоит «Сеть, звук и батарея» */
export function buttonsPlace(weg: WegItems): Place {
  const all = [...weg.left, ...weg.center, ...weg.right];
  return all.some((i) => i.type === "Plugin" && i.plugin === "@podokonnik/weg-system") ? "dock" : "bar";
}

/** вставить недостающие кнопки панели на свои места по порядку по умолчанию (стоящие где-то ещё не трогаем) */
function withBarButtons(right: ToolbarItem2[], elsewhere: (id: string) => boolean): ToolbarItem2[] {
  const out = [...right];
  const has = (id: string) => out.some((i) => i === id) || elsewhere(id);
  for (const id of BAR_BUTTONS) {
    if (has(id)) continue;
    const rank = BAR_RIGHT_ORDER.indexOf(id);
    // перед первым элементом, который по порядку стоит дальше
    const at = out.findIndex((i) => typeof i === "string" && BAR_RIGHT_ORDER.indexOf(i) > rank);
    if (at === -1) out.push(id);
    else out.splice(at, 0, id);
  }
  return out;
}

export function placeButtons(
  where: Place,
  weg: WegItems,
  toolbar: ToolbarState,
  newId: () => string = () => crypto.randomUUID(),
): { weg: WegItems; toolbar: ToolbarState } {
  const nextWeg: WegItems = {
    ...weg,
    left: weg.left.filter((i) => !isDockButton(i)),
    center: weg.center.filter((i) => !isDockButton(i)),
    right: weg.right.filter((i) => !isDockButton(i)),
  };
  if (where === "dock") {
    nextWeg.right = [
      ...nextWeg.right,
      ...DOCK_BUTTONS.map((plugin): WegItem => ({ type: "Plugin", id: newId(), plugin })),
    ];
    return {
      weg: nextWeg,
      toolbar: {
        ...toolbar,
        left: toolbar.left.filter((i) => !isBarButton(i)),
        center: toolbar.center.filter((i) => !isBarButton(i)),
        right: toolbar.right.filter((i) => !isBarButton(i)),
      },
    };
  }
  const anywhere = (id: string) => [...toolbar.left, ...toolbar.center, ...toolbar.right].some((i) => i === id);
  const leftOrCenter = (id: string) => [...toolbar.left, ...toolbar.center].some((i) => i === id);
  return {
    weg: nextWeg,
    toolbar: {
      ...toolbar,
      center: anywhere(BAR_DATE) ? toolbar.center : [...toolbar.center, BAR_DATE],
      right: withBarButtons(toolbar.right, leftOrCenter),
    },
  };
}

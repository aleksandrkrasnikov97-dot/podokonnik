// Подоконник: пункты меню (как в 5.x) и всё, что находит поиск «Найти настройку».
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { RoutePath } from "./routes.tsx";
import { widgets } from "../../state/resources.ts";

export const WALLPAPER_ROUTE = "/wallpapers";
export const LookRoute = "/look";

export interface NavEntry {
  key: string;
  route: string;
  label: string;
  desc: string;
  icon: ReactNode;
  /** слова, по которым поиск тоже находит пункт */
  words?: string;
  /** заголовок группы в меню перед этим пунктом */
  group?: string;
}

/** основные разделы — слева, как в Подоконнике 5.x */
export function useMainEntries(): NavEntry[] {
  const { t } = useTranslation();
  return [
    { key: "home", route: RoutePath.Home, label: t("podokonnik.menu.home"), desc: t("podokonnik.menu.home_d"), icon: <Icon iconName="TbHome" />, words: t("podokonnik.menu.home_w") },
    { key: "overview", route: "/overview", label: t("podokonnik.menu.overview"), desc: t("podokonnik.menu.overview_d"), icon: <Icon iconName="TbLayoutDashboard" />, words: t("podokonnik.menu.overview_w") },
    { key: "effects", group: t("podokonnik.menu.g_desk"), route: RoutePath.Effects, label: t("podokonnik.menu.effects"), desc: t("podokonnik.menu.effects_d"), icon: <Icon iconName="TbAdjustmentsHorizontal" />, words: t("podokonnik.menu.effects_w") },
    { key: "pet", route: "/pet", label: t("podokonnik.menu.pet"), desc: t("podokonnik.menu.pet_d"), icon: <Icon iconName="TbPaw" />, words: t("podokonnik.menu.pet_w") },
    { key: "wallpapers", route: WALLPAPER_ROUTE, label: t("podokonnik.menu.wallpapers"), desc: t("podokonnik.menu.wallpapers_d"), icon: <Icon iconName="TbPhoto" />, words: t("podokonnik.menu.wallpapers_w") },
    { key: "desk", route: "/desk", label: t("podokonnik.menu.desk"), desc: t("podokonnik.menu.desk_d"), icon: <Icon iconName="TbLayoutGrid" />, words: t("podokonnik.menu.desk_w") },
    { key: "look", group: t("podokonnik.menu.g_win"), route: LookRoute, label: t("podokonnik.menu.look"), desc: t("podokonnik.menu.look_d"), icon: <Icon iconName="TbDeviceDesktop" />, words: t("podokonnik.menu.look_w") },
    { key: "cursors", route: "/cursors", label: t("podokonnik.menu.cursors"), desc: t("podokonnik.menu.cursors_d"), icon: <Icon iconName="TbPointer" />, words: t("podokonnik.menu.cursors_w") },
    { key: "icons", route: "/icons", label: t("podokonnik.menu.icons"), desc: t("podokonnik.menu.icons_d"), icon: <Icon iconName="TbApps" />, words: t("podokonnik.menu.icons_w") },
    { key: "music", group: t("podokonnik.menu.g_more"), route: "/music", label: t("podokonnik.menu.music"), desc: t("podokonnik.menu.music_d"), icon: <Icon iconName="TbMusic" />, words: t("podokonnik.menu.music_w") },
    { key: "vpn", route: "/vpn", label: t("podokonnik.menu.vpn"), desc: t("podokonnik.menu.vpn_d"), icon: <Icon iconName="TbShieldLock" />, words: t("podokonnik.menu.vpn_w") },
  ];
}

export function useSettingsEntry(): NavEntry {
  const { t } = useTranslation();
  return { key: "general", route: RoutePath.General, label: t("podokonnik.menu.settings"), desc: t("podokonnik.menu.settings_d"), icon: <Icon iconName="TbSettings" />, words: t("podokonnik.menu.settings_w") };
}

/** всё, что можно найти поиском: разделы, настройки «ещё», панели и виджеты */
export function useSearchEntries(): NavEntry[] {
  const { t, i18n } = useTranslation();
  const main = useMainEntries();
  const settings = useSettingsEntry();
  const more: NavEntry[] = [
    [RoutePath.Security, "security", "MdSecurity"],
    [RoutePath.SettingsByMonitor, "monitors", "PiMonitorBold"],
    [RoutePath.SettingsByApplication, "specific_apps", "IoIosApps"],
    [RoutePath.Shortcuts, "shortcuts", "MdLaunch"],
    [RoutePath.DevTools, "developer", "PiCodeBold"],
    [RoutePath.Extras, "extras", "PiInfoFill"],
  ].map(([route, key, icon]) => ({
    key: key!,
    route: route!,
    label: t(`header.labels.${key}`),
    desc: t(`podokonnik.nav.${key}`, { defaultValue: "" }),
    icon: <Icon iconName={icon as any} />,
  }));
  const widgetEntries: NavEntry[] = widgets.value
    .filter((w) => !w.hidden)
    .map((w) => ({
      key: w.id,
      // док и верхняя панель настраиваются в «Оформлении»
      route: w.id === "@seelen/weg" || w.id === "@seelen/fancy-toolbar"
        ? "/look"
        : `/widget?${new URLSearchParams({ id: w.id })}`,
      label: getResourceText(w.metadata.displayName, i18n.language),
      desc: t(`podokonnik.nav.widget_${(w.id.split("/").pop() ?? "").replace(/-/g, "_")}`, {
        defaultValue: getResourceText(w.metadata.description, i18n.language),
      }),
      icon: <Icon iconName={(w.icon as any) || "BiSolidWidget"} />,
    }));
  // разделы, которые теперь живут внутри других страниц, — поиск их всё равно находит
  const inner: NavEntry[] = [
    { key: "studio", route: "/studio", label: t("podokonnik.menu.studio"), desc: t("podokonnik.menu.studio_d"), icon: <Icon iconName="TbBrush" />, words: t("podokonnik.menu.studio_w") },
    { key: "windows", route: LookRoute, label: t("podokonnik.menu.windows"), desc: t("podokonnik.menu.windows_d"), icon: <Icon iconName="TbAppWindow" />, words: t("podokonnik.menu.windows_w") },
  ];
  return [...main, ...inner, settings, ...more, ...widgetEntries];
}

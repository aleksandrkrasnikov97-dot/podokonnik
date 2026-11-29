import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { Tooltip } from "antd";
import { memo, useState } from "react";
import { useTranslation } from "react-i18next";
import { NavLink, useLocation } from "react-router";

import { cx } from "../../modules/shared/utils/app.ts";

import { RouteIcons, RoutePath } from "./routes.tsx";
import cs from "./index.module.css";
import { resourcesWithUpdate, themes, widgets } from "../../state/resources.ts";
import { settings } from "../../state/mod.ts";

/** пункт меню: подпись, пояснение под ней (как в Подоконнике 5.x) и слова для поиска */
interface NavEntry {
  key: string;
  route: string;
  isActive: boolean;
  label: string;
  desc: string;
  icon: React.ReactNode;
  badge?: boolean;
}

interface NavGroup {
  title: string;
  items: NavEntry[];
}

export const Navigation = memo(() => {
  const [collapsed, setCollapsed] = useState(false);
  const [query, setQuery] = useState("");

  const activeThemes = settings.value.activeThemes;

  const { t, i18n } = useTranslation();
  const location = useLocation();

  const hasResourceUpdates = resourcesWithUpdate.value.length > 0;

  const routeEntry = (route: RoutePath): NavEntry => {
    const key = route === RoutePath.Home ? "home" : route.replace("/", "");
    return {
      key: route,
      route,
      isActive: route === RoutePath.Home ? location.pathname === "/" : location.pathname.startsWith(route),
      label: t(`header.labels.${key}`),
      desc: t(`podokonnik.nav.${key}`, { defaultValue: "" }),
      icon: RouteIcons[route] ?? <Icon iconName="TbHome" />,
      badge: route === RoutePath.Resource ? hasResourceUpdates : false,
    };
  };

  const widgetEntries: NavEntry[] = widgets.value
    .filter((widget) => !widget.hidden)
    .map((widget) => {
      const name = getResourceText(widget.metadata.displayName, i18n.language);
      const short = widget.id.split("/").pop() ?? "";
      return {
        key: widget.id,
        route: `/widget?${new URLSearchParams({ id: widget.id })}`,
        isActive: location.pathname === "/widget" && new URLSearchParams(location.search).get("id") === widget.id,
        label: name,
        desc: t(`podokonnik.nav.widget_${short.replace(/-/g, "_")}`, {
          defaultValue: getResourceText(widget.metadata.description, i18n.language),
        }),
        icon: <Icon iconName={(widget.icon as any) || "BiSolidWidget"} />,
      };
    });

  const themeEntries: NavEntry[] = themes.value
    .filter((theme) => theme.settings.length && activeThemes.includes(theme.id))
    .map((theme) => ({
      key: theme.id,
      route: `/theme?${new URLSearchParams({ id: theme.id })}`,
      isActive: location.pathname === "/theme" && new URLSearchParams(location.search).get("id") === theme.id,
      label: getResourceText(theme.metadata.displayName, i18n.language),
      desc: t("podokonnik.nav.theme_settings"),
      icon: <Icon iconName="BiSolidPalette" />,
    }))
    .toSorted((a, b) => a.label.localeCompare(b.label, i18n.language));

  const groups: NavGroup[] = [
    {
      title: t("podokonnik.nav.group_main"),
      items: [routeEntry(RoutePath.Home), routeEntry(RoutePath.Effects)],
    },
    { title: t("podokonnik.nav.group_desktop"), items: widgetEntries },
    {
      title: t("podokonnik.nav.group_look"),
      items: [routeEntry(RoutePath.Resource), ...themeEntries],
    },
    {
      title: t("podokonnik.nav.group_system"),
      items: [routeEntry(RoutePath.General), routeEntry(RoutePath.Security)],
    },
    {
      title: t("podokonnik.nav.group_more"),
      items: [
        routeEntry(RoutePath.SettingsByMonitor),
        routeEntry(RoutePath.SettingsByApplication),
        routeEntry(RoutePath.Shortcuts),
        routeEntry(RoutePath.DevTools),
      ],
    },
  ];

  const q = query.trim().toLowerCase();
  const shown = q
    ? groups
      .map((g) => ({
        ...g,
        items: g.items.filter((it) => `${it.label} ${it.desc}`.toLowerCase().includes(q)),
      }))
      .filter((g) => g.items.length)
    : groups;

  return (
    <div
      className={cx(cs.navigation, {
        [cs.collapsed!]: collapsed,
      })}
    >
      <div className={cs.header}>
        <img src="./logo.svg" />
        <h1>{t("podokonnik.app_name")}</h1>
        <button
          className={cs.chevron}
          onClick={() => setCollapsed(!collapsed)}
          title={t(collapsed ? "podokonnik.nav.expand" : "podokonnik.nav.collapse")}
        >
          <Icon iconName={collapsed ? "FaChevronRight" : "FaChevronLeft"} />
        </button>
      </div>

      {!collapsed && (
        <label className={cs.find}>
          <Icon iconName="IoSearch" />
          <input
            type="search"
            value={query}
            placeholder={t("podokonnik.nav.search")}
            onChange={(e) => setQuery((e.target as HTMLInputElement).value)}
          />
        </label>
      )}

      <div className={cs.body}>
        {shown.map((group) => (
          <div key={group.title} className={cs.group}>
            {!collapsed && <div className={cs.groupTitle}>{group.title}</div>}
            {group.items.map((it) => (
              <Item key={it.key} entry={it} collapsed={collapsed} onPick={() => setQuery("")} />
            ))}
          </div>
        ))}
        {!shown.length && <div className={cs.empty}>{t("podokonnik.nav.nothing")}</div>}
      </div>

      <div className={cs.footer}>
        <Item
          collapsed={collapsed}
          entry={{
            key: RoutePath.Extras,
            route: RoutePath.Extras,
            isActive: location.pathname === RoutePath.Extras,
            label: t("podokonnik.nav.about"),
            desc: t("podokonnik.nav.extras"),
            icon: <Icon iconName="PiInfoFill" />,
          }}
        />
      </div>
    </div>
  );
});

interface ItemProps {
  entry: NavEntry;
  collapsed: boolean;
  onPick?: () => void;
}

const Item = ({ entry, collapsed, onPick }: ItemProps) => {
  return (
    <Tooltip placement="right" title={collapsed ? entry.label : null}>
      <NavLink
        to={entry.route}
        onClick={onPick}
        className={cx(cs.item, {
          [cs.active!]: entry.isActive,
        })}
      >
        <div className={cs.iconWrapper}>
          {entry.icon}
          {entry.badge && <span className={cs.badge} />}
        </div>
        <span className={cs.label}>
          {entry.label}
          {entry.desc && <small>{entry.desc}</small>}
        </span>
      </NavLink>
    </Tooltip>
  );
};

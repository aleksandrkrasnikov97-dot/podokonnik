import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import type { ThemeId } from "@seelen-ui/lib/types";
import { Button } from "antd";

import { settings } from "../../state/mod.ts";
import { themes, widgets } from "../../state/resources.ts";

import { PkGroup, PkH2, PkRow, PkSwitch } from "../../components/pk/index.tsx";

const DEFAULT_THEME = "@default/theme" as ThemeId;

/** включить/выключить тему (поверх стандартной; позже включённая — главнее) */
function toggleTheme(id: ThemeId, on: boolean) {
  const cur = settings.value.activeThemes.filter((x) => x !== id && themes.value.some((t) => t.id === x));
  const next = on ? [...cur, id] : cur;
  if (!next.includes(DEFAULT_THEME)) next.unshift(DEFAULT_THEME);
  settings.value = { ...settings.value, activeThemes: next };
}

/** «Оформление»: док, верхняя панель, окна — список, каждая строка ведёт к своим настройкам */
export function LookView() {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();

  const order = ["@seelen/weg", "@seelen/fancy-toolbar", "@seelen/window-manager", "@seelen/task-switcher", "@seelen/flyouts"];
  const list = widgets.value
    .filter((w) => !w.hidden && w.id !== "@seelen/wallpaper-manager")
    .toSorted((a, b) => {
      const ia = order.indexOf(a.id);
      const ib = order.indexOf(b.id);
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });

  // темы: стандартная — всегда снизу, её не показываем
  const themeList = themes.value
    .filter((th) => th.id !== DEFAULT_THEME && !th.id.startsWith("@deprecated"))
    .toSorted((a, b) =>
      getResourceText(a.metadata.displayName, i18n.language).localeCompare(getResourceText(b.metadata.displayName, i18n.language))
    );
  const active = settings.value.activeThemes;

  return (
    <>
      <PkH2>{t("podokonnik.look.themes")}</PkH2>
      <PkGroup>
        {themeList.map((th) => (
          <PkRow
            key={th.id}
            title={t(`podokonnik.look.thn_${th.id.replace(/[^a-z0-9]/gi, "")}`, {
              defaultValue: getResourceText(th.metadata.displayName, i18n.language),
            })}
            desc={t(`podokonnik.look.th_${th.id.replace(/[^a-z0-9]/gi, "")}`, { defaultValue: "" })}
          >
            {th.settings.length > 0 && active.includes(th.id) && (
              <Button onClick={() => navigate(`/theme?${new URLSearchParams({ id: th.id })}`)}>
                {t("podokonnik.look.theme_setup")}
              </Button>
            )}
            <PkSwitch value={active.includes(th.id)} onChange={(on) => toggleTheme(th.id, on)} />
          </PkRow>
        ))}
      </PkGroup>

      <PkH2>{t("podokonnik.look.panels")}</PkH2>
      <PkGroup>
        {list.map((w) => (
          <PkRow
            key={w.id}
            title={
              <span style={{ display: "inline-flex", gap: 10, alignItems: "center" }}>
                <Icon iconName={(w.icon as any) || "BiSolidWidget"} />
                {getResourceText(w.metadata.displayName, i18n.language)}
              </span>
            }
            desc={t(`podokonnik.nav.widget_${(w.id.split("/").pop() ?? "").replace(/-/g, "_")}`, {
              defaultValue: getResourceText(w.metadata.description, i18n.language),
            })}
            onClick={() => navigate(`/widget?${new URLSearchParams({ id: w.id })}`)}
          >
            <Icon iconName="FaChevronRight" />
          </PkRow>
        ))}
      </PkGroup>
    </>
  );
}

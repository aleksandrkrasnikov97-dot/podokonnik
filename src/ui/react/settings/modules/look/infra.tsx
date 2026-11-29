import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import { widgets } from "../../state/resources.ts";

import { PkGroup, PkH2, PkRow } from "../../components/pk/index.tsx";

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

  return (
    <>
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

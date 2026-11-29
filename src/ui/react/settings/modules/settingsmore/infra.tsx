import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import { RoutePath } from "../../components/navigation/routes.tsx";

import { PkGroup, PkH2, PkRow } from "../../components/pk/index.tsx";

/** «Ещё» внизу страницы «Настройки»: всё, что раньше было отдельными пунктами меню */
export function MoreSettings() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const items: [RoutePath, string][] = [
    [RoutePath.Security, "security"],
    [RoutePath.SettingsByMonitor, "monitors"],
    [RoutePath.SettingsByApplication, "specific_apps"],
    [RoutePath.Shortcuts, "shortcuts"],
    [RoutePath.DevTools, "developer"],
    [RoutePath.Extras, "extras"],
  ];
  return (
    <>
      <PkH2>{t("podokonnik.more_title")}</PkH2>
      <PkGroup>
        {items.map(([route, key]) => (
          <PkRow
            key={key}
            title={t(key === "extras" ? "podokonnik.nav.about" : `header.labels.${key}`)}
            desc={t(`podokonnik.nav.${key}`)}
            onClick={() => navigate(route)}
          >
            <Icon iconName="FaChevronRight" />
          </PkRow>
        ))}
      </PkGroup>
    </>
  );
}

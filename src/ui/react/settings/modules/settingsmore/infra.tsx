import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import { RoutePath } from "../../components/navigation/routes.tsx";

import { PkGroup, PkH2, PkRow, PkSwitch } from "../../components/pk/index.tsx";
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Button, Modal, Select } from "antd";
import { useEffect, useState } from "react";
import type { PodokonnikSaver } from "@seelen-ui/lib/types";
import { fxSettings, loadFxSettings, patchFxSettings } from "../podokonnik/application.ts";
import { getUnstableOptimizations, setUnstableOptimizations } from "../developer/application.ts";

const act = (action: string) => invoke(SeelenCommand.PodokonnikAppAction, { action }).catch(() => {});
const open = (url: string) => invoke(SeelenCommand.OpenFile, { path: url }).catch(() => window.open(url, "_blank"));

/** раздел «Подоконник» в настройках: обновления, горячие клавиши, данные, журнал, сброс, о программе, выход */
export function PodokonnikAppSettings() {
  const { t } = useTranslation();
  useEffect(() => {
    loadFxSettings();
  }, []);
  const fx = fxSettings.value;
  const [saver, setSaver] = useState<PodokonnikSaver | null>(null);
  const [vlite, setVlite] = useState<boolean | null>(null);
  useEffect(() => {
    invoke(SeelenCommand.PodokonnikVideoLiteGet).then(setVlite).catch(() => {});
  }, []);
  useEffect(() => {
    invoke(SeelenCommand.PodokonnikSaverGet).then(setSaver).catch(() => {});
  }, []);
  const setSaverOn = async (on: boolean, minutes: number) => {
    try {
      await invoke(SeelenCommand.PodokonnikSaverSet, { on, minutes });
    } catch {
      // ничего: покажем, что на самом деле
    }
    invoke(SeelenCommand.PodokonnikSaverGet).then(setSaver).catch(() => {});
  };
  return (
    <>
      <PkH2>{t("podokonnik.app.title")}</PkH2>
      <PkGroup>
        {saver && (
          <PkRow title={t("podokonnik.app.saver")} desc={t("podokonnik.app.saver_d")}>
            <PkSwitch value={saver.on} onChange={(on) => setSaverOn(on, saver.minutes)} />
          </PkRow>
        )}
        {saver?.on && (
          <PkRow title={t("podokonnik.app.saver_min")} desc={t("podokonnik.app.saver_min_d")}>
            <Select
              value={saver.minutes}
              popupMatchSelectWidth={false}
              options={[1, 3, 5, 10, 15, 20, 30, 45, 60].map((m) => ({ value: m, label: t("podokonnik.app.min", { n: m }) }))}
              onChange={(m: number) => setSaverOn(true, m)}
            />
            <Button onClick={() => invoke(SeelenCommand.PodokonnikSaverTest)}>{t("podokonnik.app.saver_test")}</Button>
          </PkRow>
        )}
        <PkRow title={t("podokonnik.app.ram")} desc={t("podokonnik.app.ram_d")}>
          <PkSwitch value={getUnstableOptimizations()} onChange={setUnstableOptimizations} />
        </PkRow>
        {vlite !== null && (
          <PkRow title={t("podokonnik.app.vlite")} desc={t("podokonnik.app.vlite_d")}>
            <PkSwitch
              value={vlite}
              onChange={(on) => {
                setVlite(on);
                invoke(SeelenCommand.PodokonnikVideoLiteSet, { on }).catch(() => {});
              }}
            />
          </PkRow>
        )}
        <PkRow title={t("podokonnik.app.updates")} desc={t("podokonnik.app.updates_d")}>
          <Button onClick={() => act("check_update")}>{t("podokonnik.app.updates_btn")}</Button>
        </PkRow>
        {fx && (
          <PkRow title={t("podokonnik.app.hotkeys")} desc={t("podokonnik.app.hotkeys_d")}>
            <PkSwitch value={fx.hotkeys} onChange={(hotkeys) => patchFxSettings({ hotkeys })} />
          </PkRow>
        )}
        <PkRow title={t("podokonnik.app.data")} desc={t("podokonnik.app.data_d")}>
          <Button onClick={() => act("open_data")}>{t("podokonnik.app.open")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.log")} desc={t("podokonnik.app.log_d")}>
          <Button onClick={() => act("open_log")}>{t("podokonnik.app.open")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.reset")} desc={t("podokonnik.app.reset_d")}>
          <Button
            onClick={() =>
              Modal.confirm({
                title: t("podokonnik.app.reset_q"),
                okText: t("podokonnik.app.reset_btn"),
                cancelText: t("podokonnik.app.cancel"),
                centered: true,
                onOk: async () => {
                  await act("reset");
                  loadFxSettings();
                },
              })}
          >
            {t("podokonnik.app.reset_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.app.about")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.app.site")} desc="aleksandrkrasnikov97-dot.github.io/podokonnik">
          <Button onClick={() => open("https://aleksandrkrasnikov97-dot.github.io/podokonnik/")}>{t("podokonnik.app.open")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.feedback")} desc={t("podokonnik.app.feedback_d")}>
          <Button onClick={() => open("mailto:krasnenkiysashka@gmail.com")}>{t("podokonnik.app.write")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.donate")} desc={t("podokonnik.app.donate_d")}>
          <Button onClick={() => open("https://www.donationalerts.com/r/aleshikat")}>{t("podokonnik.app.donate_btn")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.quit")} desc={t("podokonnik.app.quit_d")}>
          <Button danger onClick={() => act("quit")}>{t("podokonnik.app.quit_btn")}</Button>
        </PkRow>
      </PkGroup>
    </>
  );
}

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

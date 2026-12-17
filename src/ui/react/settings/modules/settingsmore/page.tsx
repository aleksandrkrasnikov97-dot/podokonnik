// Подоконник 6.0.8: «Настройки» одной страницей и по порядку — общее, производительность (всё, что влияет на
// нагрузку, в одном месте), горячие клавиши, данные, о программе, для опытных. Раньше это было разбросано:
// производительность — в трёх местах, заставка — здесь, «О программе» — дважды.
import { invoke, SeelenCommand, SupportedLanguages } from "@seelen-ui/lib";
import { PerformanceMode } from "@seelen-ui/lib/types";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, Input, InputNumber, Modal, Select } from "antd";
import { useEffect, useTransition } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import { RoutePath } from "../../components/navigation/routes.tsx";
import { PkGroup, PkH2, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";
import { startup } from "../shared/tauri/infra.ts";
import { autostart } from "../../state/system.ts";
import {
  getDateFormat,
  getHardwareAcceleration,
  getLanguage,
  getPerformanceMode,
  getPollingInterval,
  getStartOfWeek,
  getSuspendOnGameMode,
  patchPerformanceMode,
  setDateFormat,
  setHardwareAcceleration,
  setLanguage,
  setPollingInterval,
  setStartOfWeek,
  setSuspendOnGameMode,
} from "../general/application.ts";
import { Colors } from "../general/infra/Colors.tsx";
import { SaverRows } from "./infra.tsx";
import { BackupRow, VersionsRow } from "./data.tsx";
import { FxPerformanceRows } from "../podokonnik/infra.tsx";
import { fxSettings, loadFxSettings, patchFxSettings } from "../podokonnik/application.ts";
import { getUnstableOptimizations, setUnstableOptimizations } from "../developer/application.ts";

const act = (action: string) => invoke(SeelenCommand.PodokonnikAppAction, { action }).catch(() => {});
const open = (url: string) => invoke(SeelenCommand.OpenFile, { path: url }).catch(() => window.open(url, "_blank"));

export function SettingsPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [changingAutostart, startTransition] = useTransition();
  useEffect(() => {
    loadFxSettings();
  }, []);
  const fx = fxSettings.value;
  const perf = getPerformanceMode();

  const onAutoStart = (value: boolean) =>
    startTransition(async () => {
      try {
        if (value) await startup.enable();
        else await startup.disable();
        autostart.value = await startup.isEnabled();
      } catch (e) {
        console.error(e);
      }
    });

  const modes = [
    { value: PerformanceMode.Disabled, label: t("podokonnik.set.mode_off") },
    { value: PerformanceMode.Minimal, label: t("podokonnik.set.mode_min") },
    { value: PerformanceMode.Extreme, label: t("podokonnik.set.mode_max") },
  ];

  const link = (route: string, title: string, desc: string) => (
    <PkRow key={route} title={title} desc={desc} onClick={() => navigate(route)}>
      <Icon iconName="FaChevronRight" />
    </PkRow>
  );

  return (
    <>
      <PkH2>{t("podokonnik.set.general")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.set.autostart")} desc={t("podokonnik.set.autostart_d")}>
          <PkSwitch value={!!autostart.value} onChange={(v) => !changingAutostart && onAutoStart(v)} />
        </PkRow>
        <PkRow title={t("general.language")}>
          <Select
            showSearch
            style={{ width: 200 }}
            value={getLanguage()}
            options={[...SupportedLanguages]}
            filterOption={(q, o) =>
              !o || o.label.toLowerCase().includes(q.toLowerCase()) || o.enLabel.toLowerCase().includes(q.toLowerCase())}
            onSelect={(v) => setLanguage(v)}
          />
        </PkRow>
        <PkRow title={t("general.date_format")} desc={t("podokonnik.set.date_d")}>
          <Input
            style={{ width: 200 }}
            placeholder="YYYY-MM-DD"
            value={getDateFormat()}
            onChange={(e) => setDateFormat(e.currentTarget.value)}
          />
        </PkRow>
        <PkRow title={t("general.start_of_week")}>
          <Select
            style={{ width: 200 }}
            value={getStartOfWeek()}
            options={[
              { label: t("general.monday"), value: "Monday" },
              { label: t("general.sunday"), value: "Sunday" },
              { label: t("general.saturday"), value: "Saturday" },
            ]}
            onSelect={(v) => setStartOfWeek(v)}
          />
        </PkRow>
      </PkGroup>
      <Colors />

      {/* Подоконник 6.1.4: выход, удаление и заставку искали и не находили — собраны наверху */}
      <PkH2>{t("podokonnik.set.manage")}</PkH2>
      <PkGroup>
        <SaverRows />
        <PkRow title={t("podokonnik.app.quit")} desc={t("podokonnik.app.quit_d")}>
          <Button danger onClick={() => act("quit")}>{t("podokonnik.app.quit_btn")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.set.uninstall")} desc={t("podokonnik.set.uninstall_d")}>
          <Button onClick={() => invoke(SeelenCommand.OpenFile, { path: "ms-settings:appsfeatures" }).catch(() => {})}>
            {t("podokonnik.set.uninstall_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.set.perf")}</PkH2>
      <PkGroup>
        <FxPerformanceRows />
        <PkRow title={t("podokonnik.app.ram")} desc={t("podokonnik.app.ram_d")}>
          <PkSwitch value={getUnstableOptimizations()} onChange={setUnstableOptimizations} />
        </PkRow>
        <PkRow title={t("podokonnik.set.plugged")} desc={t("podokonnik.set.plugged_d")}>
          <PkSeg value={perf.default} options={modes} onChange={(v) => patchPerformanceMode({ default: v })} />
        </PkRow>
        <PkRow title={t("podokonnik.set.saver")} desc={t("podokonnik.set.saver_d")}>
          <PkSeg
            value={perf.onEnergySaver}
            options={modes}
            onChange={(v) => patchPerformanceMode({ onEnergySaver: v })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.set.games")} desc={t("podokonnik.set.games_d")}>
          <PkSwitch value={getSuspendOnGameMode()} onChange={setSuspendOnGameMode} />
        </PkRow>
        <PkRow title={t("podokonnik.set.gpu")} desc={t("podokonnik.set.gpu_d")}>
          <PkSwitch value={getHardwareAcceleration()} onChange={setHardwareAcceleration} />
        </PkRow>
        <PkRow title={t("podokonnik.set.poll")} desc={t("podokonnik.set.poll_d")}>
          <InputNumber
            style={{ width: 90 }}
            min={1}
            step={1}
            precision={0}
            value={getPollingInterval()}
            onChange={(v) => v !== null && setPollingInterval(v)}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.set.keys")}</PkH2>
      <PkGroup>
        {fx && (
          <PkRow title={t("podokonnik.app.hotkeys")} desc={t("podokonnik.app.hotkeys_d")}>
            <PkSwitch value={fx.hotkeys} onChange={(hotkeys) => patchFxSettings({ hotkeys })} />
          </PkRow>
        )}
        {link(RoutePath.Shortcuts, t("podokonnik.set.all_keys"), t("podokonnik.set.all_keys_d"))}
      </PkGroup>

      <PkH2>{t("podokonnik.set.data")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.app.updates")} desc={t("podokonnik.app.updates_d")}>
          <Button onClick={() => act("check_update")}>{t("podokonnik.app.updates_btn")}</Button>
        </PkRow>
        <VersionsRow />
        <BackupRow />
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
          <Button onClick={() => open("https://aleksandrkrasnikov97-dot.github.io/podokonnik/")}>
            {t("podokonnik.app.open")}
          </Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.feedback")} desc={t("podokonnik.app.feedback_d")}>
          <Button onClick={() => open("mailto:krasnenkiysashka@gmail.com")}>{t("podokonnik.app.write")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.app.donate")} desc={t("podokonnik.app.donate_d")}>
          <Button onClick={() => open("https://www.donationalerts.com/r/aleshikat")}>
            {t("podokonnik.app.donate_btn")}
          </Button>
        </PkRow>
        {link(RoutePath.Extras, t("podokonnik.set.version"), t("podokonnik.nav.extras"))}
      </PkGroup>

      <PkH2>{t("podokonnik.set.pro")}</PkH2>
      <PkGroup>
        {link(RoutePath.SettingsByMonitor, t("header.labels.monitors"), t("podokonnik.nav.monitors"))}
        {link(RoutePath.SettingsByApplication, t("header.labels.specific_apps"), t("podokonnik.nav.specific_apps"))}
        {link(RoutePath.Security, t("header.labels.security"), t("podokonnik.nav.security"))}
        {link(RoutePath.DevTools, t("header.labels.developer"), t("podokonnik.nav.developer"))}
      </PkGroup>
    </>
  );
}

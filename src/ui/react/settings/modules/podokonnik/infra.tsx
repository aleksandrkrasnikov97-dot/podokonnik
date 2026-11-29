import { useEffect } from "react";
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Button } from "antd";
import { useTranslation } from "react-i18next";

import { fxSettings, loadFxSettings, patchFxSettings } from "./application.ts";

import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";

/** «Эффекты» — как в Подоконнике 5.x: погода, сугробы, живность, когда снег прячется */
export function PodokonnikEffects() {
  const { t } = useTranslation();

  useEffect(() => {
    loadFxSettings();
  }, []);

  const s = fxSettings.value;
  if (!s) return null;
  const off = !s.enabled;

  return (
    <>
      <PkH2>{t("podokonnik.weather")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.fx.weather")} desc={t("podokonnik.fx.weather_d")}>
          <PkSwitch value={s.enabled} onChange={(enabled) => patchFxSettings({ enabled })} />
        </PkRow>
        <PkRow title={t("podokonnik.season_mode")} desc={t("podokonnik.fx.season_d")}>
          <PkSeg
            value={s.seasonMode}
            options={[0, 1, 2, 3, 4].map((v) => ({ value: v, label: t(`podokonnik.season.${v}`) }))}
            onChange={(seasonMode) => patchFxSettings({ seasonMode })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.fx.intensity")} desc={t("podokonnik.fx.intensity_d")} off={off}>
          <PkRange value={s.intensity} onChange={(intensity) => patchFxSettings({ intensity })} />
        </PkRow>
        <PkRow title={t("podokonnik.wind")} desc={t("podokonnik.fx.wind_d")} off={off}>
          <PkRange value={s.wind} onChange={(wind) => patchFxSettings({ wind })} />
        </PkRow>
        <PkRow title={t("podokonnik.rain_mode")} desc={t("podokonnik.fx.rain_d")} off={off}>
          <PkSeg
            value={s.rainMode}
            options={[0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.rain.${v}`) }))}
            onChange={(rainMode) => patchFxSettings({ rainMode })}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.fx.caps_title")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.fx.caps_windows")} desc={t("podokonnik.fx.caps_windows_d")}>
          <PkSwitch value={s.capsWindows} onChange={(capsWindows) => patchFxSettings({ capsWindows })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.caps_taskbar")} desc={t("podokonnik.fx.caps_taskbar_d")}>
          <PkSwitch value={s.capsTaskbar} onChange={(capsTaskbar) => patchFxSettings({ capsTaskbar })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.interact")} desc={t("podokonnik.fx.interact_d")}>
          <PkSwitch value={s.interact} onChange={(interact) => patchFxSettings({ interact })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.snowmen")} desc={t("podokonnik.fx.snowmen_d")}>
          <PkSwitch value={s.snowmen} onChange={(snowmen) => patchFxSettings({ snowmen })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.dozer")} desc={t("podokonnik.fx.dozer_d")}>
          <Button onClick={() => invoke(SeelenCommand.PodokonnikFxAction, { action: "dozer" })}>
            {t("podokonnik.fx.dozer_btn")}
          </Button>
          <PkSwitch value={s.dozer} onChange={(dozer) => patchFxSettings({ dozer })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.dozer_every")} desc={t("podokonnik.fx.dozer_every_d")} off={!s.dozer}>
          <PkSeg
            value={s.dozerEvery}
            options={[0, 30, 60, 300].map((v) => ({ value: v, label: t(`podokonnik.fx.de_${v}`) }))}
            onChange={(dozerEvery) => patchFxSettings({ dozerEvery })}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.life")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.critters")} desc={t("podokonnik.fx.critters_d")}>
          <PkSwitch value={s.critters} onChange={(critters) => patchFxSettings({ critters })} />
        </PkRow>
        <PkRow title={t("podokonnik.fireflies_label")} desc={t("podokonnik.fx.fireflies_d")}>
          <PkSeg
            value={s.fireflies}
            options={[0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.fireflies.${v}`) }))}
            onChange={(fireflies) => patchFxSettings({ fireflies })}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.fx.hide_title")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.fx.hide_fullscreen")} desc={t("podokonnik.fx.hide_fullscreen_d")}>
          <PkSwitch value={s.hideFullscreen} onChange={(hideFullscreen) => patchFxSettings({ hideFullscreen })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.hide_maximized")} desc={t("podokonnik.fx.hide_maximized_d")}>
          <PkSwitch value={s.hideMaximized} onChange={(hideMaximized) => patchFxSettings({ hideMaximized })} />
        </PkRow>
        <PkRow title={t("podokonnik.fx.bg_only")} desc={t("podokonnik.fx.bg_only_d")}>
          <PkSwitch value={s.bgOnly} onChange={(bgOnly) => patchFxSettings({ bgOnly })} />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.performance")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.fps")} desc={t("podokonnik.fx.fps_d")}>
          <PkSeg
            value={s.fps}
            options={[30, 60, 120, 144].map((v) => ({ value: v, label: `${v}` }))}
            onChange={(fps) => patchFxSettings({ fps })}
          />
        </PkRow>
      </PkGroup>
    </>
  );
}

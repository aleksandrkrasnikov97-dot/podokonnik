import { useEffect, useState } from "react";
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Button, Input, Select } from "antd";
import cs from "./infra.module.css";
import { useTranslation } from "react-i18next";

import { fxSettings, loadFxSettings, patchFxSettings, setWeatherCity } from "./application.ts";
import { settings as appSettings } from "../../state/mod.ts";

import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";

/** быстрый выбор качества (как в 5.x) */
const QUALITY = {
  max: { fps: 60, light: false, battery: 0 },
  bal: { fps: 30, light: false, battery: 1 },
  eco: { fps: 30, light: true, battery: 2 },
};

/** «Эффекты» — как в Подоконнике 5.x: погода, сугробы, живность, когда снег прячется */
export function PodokonnikEffects() {
  const { t } = useTranslation();
  const [city, setCity] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    loadFxSettings();
  }, []);

  const s = fxSettings.value;
  if (!s) return null;
  const findCity = async () => {
    setBusy(true);
    setErr(await setWeatherCity(city ?? s.weatherCity));
    setCity(null);
    setBusy(false);
  };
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
        <PkRow
          title={t("podokonnik.fx.real_weather")}
          desc={err ?? (s.weatherOn && s.weatherText ? s.weatherText : t("podokonnik.fx.real_weather_d"))}
          off={off}
        >
          <PkSwitch
            value={s.weatherOn}
            onChange={(weatherOn) => {
              if (weatherOn && !s.weatherCity) {
                setErr(t("podokonnik.fx.city_first"));
                return;
              }
              setErr(null);
              patchFxSettings({ weatherOn });
            }}
          />
        </PkRow>
        <PkRow title={t("podokonnik.fx.city")} desc={t("podokonnik.fx.city_d")} off={off}>
          <Input
            className={cs.city}
            value={city ?? s.weatherCity}
            placeholder={t("podokonnik.fx.city_ph")}
            onChange={(e) => setCity((e.target as HTMLInputElement).value)}
            onPressEnter={findCity}
          />
          <Button loading={busy} onClick={findCity}>
            {t("podokonnik.fx.city_btn")}
          </Button>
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

      <PkH2>{t("podokonnik.hol.title")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.hol.holiday")} desc={t("podokonnik.hol.holiday_d")}>
          <Select
            style={{ width: 210 }}
            value={s.holidayMode}
            options={[0, 1, 2, 6, 3, 5, 7, 8, 9, 4, 10].map((v) => ({ value: v, label: t(`podokonnik.hol.m${v}`) }))}
            onChange={(holidayMode: number) => patchFxSettings({ holidayMode })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.hol.custom")} desc={t("podokonnik.hol.custom_d")}>
          <div className={cs.cust}>
            <Select
              style={{ width: 70 }}
              value={s.custDay || undefined}
              placeholder={t("podokonnik.hol.day")}
              options={Array.from({ length: 31 }, (_, i) => ({ value: i + 1, label: `${i + 1}` }))}
              onChange={(custDay: number) => patchFxSettings({ custDay })}
            />
            <Select
              style={{ width: 120 }}
              value={s.custMon || undefined}
              placeholder={t("podokonnik.hol.month")}
              options={Array.from({ length: 12 }, (_, i) => ({ value: i + 1, label: t(`podokonnik.hol.mon${i + 1}`) }))}
              onChange={(custMon: number) => patchFxSettings({ custMon })}
            />
            <Select
              style={{ width: 120 }}
              value={s.custFx}
              options={[0, 1, 2, 3].map((v) => ({ value: v, label: t(`podokonnik.hol.cfx${v}`) }))}
              onChange={(custFx: number) => patchFxSettings({ custFx })}
            />
            <Input
              style={{ width: 200 }}
              defaultValue={s.custText}
              placeholder={t("podokonnik.hol.text_ph")}
              maxLength={60}
              onBlur={(e) => patchFxSettings({ custText: (e.target as HTMLInputElement).value })}
            />
          </div>
        </PkRow>
        <PkRow title={t("podokonnik.hol.countdown")} desc={t("podokonnik.hol.countdown_d")}>
          <PkSwitch value={s.countdown} onChange={(countdown) => patchFxSettings({ countdown })} />
        </PkRow>
        <PkRow title={t("podokonnik.hol.fireworks")} desc={t("podokonnik.hol.fireworks_d")}>
          <Button onClick={() => invoke(SeelenCommand.PodokonnikFxAction, { action: "fireworks" })}>
            {t("podokonnik.hol.fireworks_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.hol.ny")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.hol.garland")} desc={t("podokonnik.hol.garland_d")}>
          <PkSeg
            value={s.garland}
            options={[0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.hol.g${v}`) }))}
            onChange={(garland) => patchFxSettings({ garland })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.hol.where")} off={s.garland === 0}>
          <PkSeg
            value={s.garlandWhere}
            options={[0, 1].map((v) => ({ value: v, label: t(`podokonnik.hol.w${v}`) }))}
            onChange={(garlandWhere) => patchFxSettings({ garlandWhere })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.hol.bulb")} off={s.garland === 0}>
          <PkSeg
            value={s.garlandBulb}
            options={[0, 1, 2, 3].map((v) => ({ value: v, label: t(`podokonnik.hol.b${v}`) }))}
            onChange={(garlandBulb) => patchFxSettings({ garlandBulb })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.hol.mode")} off={s.garland === 0}>
          <Select
            style={{ width: 190 }}
            value={s.garlandMode}
            options={[0, 1, 2, 4, 5, 3].map((v) => ({ value: v, label: t(`podokonnik.hol.gm${v}`) }))}
            onChange={(garlandMode: number) => patchFxSettings({ garlandMode })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.hol.color")} off={s.garland === 0}>
          <Select
            style={{ width: 190 }}
            value={s.garlandColor}
            options={[0, 1, 2, 3, 4, 5, 6].map((v) => ({ value: v, label: t(`podokonnik.hol.gc${v}`) }))}
            onChange={(garlandColor: number) => patchFxSettings({ garlandColor })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.hol.big")} desc={t("podokonnik.hol.big_d")}>
          <Button onClick={() => invoke(SeelenCommand.PodokonnikFxAction, { action: "ny_demo" })}>
            {t("podokonnik.hol.big_btn")}
          </Button>
          <PkSwitch value={s.nyBig} onChange={(nyBig) => patchFxSettings({ nyBig })} />
        </PkRow>
        <PkRow title={t("podokonnik.hol.dress")} desc={t("podokonnik.hol.dress_d")}>
          <PkSwitch value={s.nyDress} onChange={(nyDress) => patchFxSettings({ nyDress })} />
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

    </>
  );
}

/** Подоконник 6.0.8: качество эффектов — теперь в «Настройки → Производительность», рядом со всем остальным,
 *  что влияет на нагрузку */
export function FxPerformanceRows() {
  const { t } = useTranslation();
  // 6.1.4: сколько у компьютера памяти и потоков — чтобы сказать, почему режим для слабого ПК включился сам
  const [hw, setHw] = useState<{ on: boolean; weak: boolean; ramMb: number; threads: number } | null>(null);
  const [lightAtStart, setLightAtStart] = useState<boolean | null>(null);
  useEffect(() => {
    loadFxSettings();
    invoke(SeelenCommand.PodokonnikLowEnd)
      .then((v) => {
        const h = v as unknown as { on: boolean; weak: boolean; ramMb: number; threads: number };
        setHw(h);
        setLightAtStart(h.on);
      })
      .catch(() => {});
  }, []);
  const s = fxSettings.value;
  if (!s) return null;
  const battery = appSettings.value.performanceMode.onBattery !== "Disabled" ? 2 : Math.min(s.battery, 1);
  const quality = (Object.keys(QUALITY) as (keyof typeof QUALITY)[]).find((k) => {
    const q = QUALITY[k];
    return q.fps === s.fps && q.light === s.light && q.battery === battery;
  }) ?? "custom";
  return (
    <>
        <PkRow title={t("podokonnik.q.title")} desc={t(`podokonnik.q.d_${quality}`)}>
          <PkSeg<string>
            value={quality}
            options={["max", "bal", "eco"].map((v) => ({ value: v, label: t(`podokonnik.q.${v}`) }))}
            onChange={(q) => q in QUALITY && patchFxSettings(QUALITY[q as keyof typeof QUALITY])}
          />
        </PkRow>
        <PkRow
          title={t("podokonnik.q.light")}
          desc={
            <>
              {t("podokonnik.q.light_d")}
              {hw && hw.ramMb > 0 && (
                <>
                  <br />
                  {t(hw.weak ? "podokonnik.q.light_weak" : "podokonnik.q.light_hw", {
                    ram: (hw.ramMb / 1024).toFixed(hw.ramMb < 10240 ? 1 : 0).replace(".0", ""),
                    threads: hw.threads,
                  })}
                </>
              )}
              {lightAtStart !== null && lightAtStart !== s.light && (
                <>
                  <br />
                  <b>{t("podokonnik.q.light_restart")}</b>
                </>
              )}
            </>
          }
        >
          <PkSwitch value={s.light} onChange={(light) => patchFxSettings({ light })} />
        </PkRow>
        <PkRow
          title={t("podokonnik.q.battery")}
          desc={s.onBattery ? t("podokonnik.q.battery_now") : t("podokonnik.q.battery_d")}
        >
          <PkSeg
            value={battery}
            options={[0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.q.bat_${v}`) }))}
            onChange={(b) => patchFxSettings({ battery: b })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.fps")} desc={t("podokonnik.fx.fps_d")}>
          <PkSeg
            value={s.fps}
            options={[30, 60, 120, 144].map((v) => ({ value: v, label: `${v}` }))}
            onChange={(fps) => patchFxSettings({ fps })}
          />
        </PkRow>
    </>
  );
}

import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { NavLink, useNavigate } from "react-router";

import { WALLPAPER_ROUTE } from "../../components/navigation/entries.tsx";
import { fxSettings, loadFxSettings, patchFxSettings } from "../podokonnik/application.ts";

import { HeroCanvas } from "./Hero.tsx";
import { NoticeSlider } from "./News.tsx";
import cs from "./index.module.css";

const SEASON_ICONS = ["BsSnow", "PiFlowerFill", "PiSunFill", "GiMapleLeaf"] as const;
const CAP_COLORS = ["#f4f7ff", "#5f9a3a", "#6a9e3c", "#c8641e"];

export function calendarSeason(): number {
  const m = new Date().getMonth() + 1;
  if (m === 12 || m <= 2) return 0;
  if (m <= 5) return 1;
  if (m <= 8) return 2;
  return 3;
}

/** главная — как в Подоконнике 5.x */
export function Home({ embedded = false }: { embedded?: boolean }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [guide, setGuide] = useState(() => localStorage.getItem("pk-guide-closed") !== "1");

  useEffect(() => {
    loadFxSettings();
  }, []);

  const s = fxSettings.value;
  const mode = s?.seasonMode ?? 4;
  const season = mode >= 0 && mode < 4 ? mode : calendarSeason();

  const closeGuide = () => {
    localStorage.setItem("pk-guide-closed", "1");
    setGuide(false);
  };

  const tiles = s
    ? [
      { key: "enabled", on: s.enabled, icon: SEASON_ICONS[season], title: t("podokonnik.home.tile_weather"), sub: t(`podokonnik.home.season_hint_${season}`) },
      { key: "capsWindows", on: s.capsWindows, icon: "TbAppWindow", title: t("podokonnik.home.tile_caps"), sub: t("podokonnik.home.tile_caps_d") },
      { key: "capsTaskbar", on: s.capsTaskbar, icon: "TbLayoutBottombar", title: t("podokonnik.home.tile_taskbar"), sub: t("podokonnik.home.tile_taskbar_d") },
      { key: "critters", on: s.critters, icon: "PiButterflyBold", title: t("podokonnik.home.tile_critters"), sub: t("podokonnik.home.tile_critters_d") },
      { key: "fireflies", on: s.fireflies > 0, icon: "PiSparkleBold", title: t("podokonnik.home.tile_fireflies"), sub: t("podokonnik.home.tile_fireflies_d") },
    ]
    : [];

  return (
    <div className={cs.home}>
      <div className={cs.hero}>
        <HeroCanvas season={season} />
        <div className={cs.frame} style={{ "--cap": CAP_COLORS[season] } as any}>
          <i style={{ left: 12 }} />
          <i style={{ left: 28 }} />
          <i style={{ left: 44 }} />
        </div>
        <div className={cs.heroSeasons}>
          {[0, 1, 2, 3, 4].map((m) => (
            <button key={m} aria-pressed={mode === m} onClick={() => patchFxSettings({ seasonMode: m })}>
              <Icon iconName={(m === 4 ? "TbCalendar" : SEASON_ICONS[m]) as any} />
              {t(`podokonnik.season.${m}`)}
            </button>
          ))}
        </div>
        <div className={cs.caption}>
          <div className={cs.seasonName}>{t(`podokonnik.season.${season}`)}</div>
          <p>{t(`podokonnik.home.hero_${season}`)}</p>
          <button className={cs.shake} onClick={() => invoke(SeelenCommand.PodokonnikFxAction, { action: "shake" })}>
            <Icon iconName="TbWind" /> {t("podokonnik.home.shake")}
          </button>
        </div>
      </div>

      {guide && !embedded && (
        <div className={cs.guide}>
          <div className={cs.guideText}>
            <b>{t("podokonnik.home.guide_title")}</b>
            <ul>
              {(["effects", "wallpapers", "resources", "look", "settings"] as const).map((k) => (
                <li key={k}>
                  <b>{t(`podokonnik.menu.${k}`)}</b>
                  {k === "settings" ? ` ${t("podokonnik.home.guide_settings_where")}` : ""} — {t(`podokonnik.home.guide_${k}`)}
                </li>
              ))}
            </ul>
            <small>{t("podokonnik.home.guide_search")}</small>
          </div>
          <button className={cs.btn} onClick={closeGuide}>
            {t("podokonnik.home.guide_ok")}
          </button>
        </div>
      )}

      <h2>{t("podokonnik.home.enabled_title")}</h2>
      <p className={cs.hint}>{t("podokonnik.home.enabled_hint")}</p>
      <div className={cs.tiles}>
        {tiles.map((tile) => (
          <button
            key={tile.key}
            className={cs.tile}
            aria-pressed={tile.on}
            onClick={() =>
              patchFxSettings(
                tile.key === "fireflies" ? { fireflies: tile.on ? 0 : 1 } : { [tile.key]: !tile.on },
              )}
          >
            <span className={cs.badge}>{tile.on ? t("podokonnik.home.on") : t("podokonnik.home.off")}</span>
            <span className={cs.toggle} data-on={tile.on ? "" : undefined} aria-hidden="true" />
            <Icon iconName={tile.icon as any} size={24} />
            <span className={cs.iconBox}>
              <Icon iconName={tile.icon as any} size={21} />
            </span>
            <b>{tile.title}</b>
            <small>{tile.sub}</small>
          </button>
        ))}
        <button className={cs.tile} onClick={() => navigate(WALLPAPER_ROUTE)}>
          <span className={cs.chev}>
            <Icon iconName="FaChevronRight" />
          </span>
          <Icon iconName="TbPhoto" size={24} />
          <span className={cs.iconBox}>
            <Icon iconName="TbPhoto" size={21} />
          </span>
          <b>{t("podokonnik.menu.wallpapers")}</b>
          <small>{t("podokonnik.home.tile_wallpapers_d")}</small>
        </button>
      </div>

      {!embedded && (
      <div className={cs.seasonsBlock}>
      <h2>{t("podokonnik.home.season_title")}</h2>
      <div className={cs.seasons}>
        {[0, 1, 2, 3, 4].map((m) => (
          <button
            key={m}
            className={cs.season}
            aria-pressed={mode === m}
            onClick={() => patchFxSettings({ seasonMode: m })}
          >
            <Icon iconName={(m === 4 ? "TbCalendar" : SEASON_ICONS[m]) as any} size={26} />
            <span>{t(`podokonnik.season.${m}`)}</span>
            <small>
              {m === 4
                ? t("podokonnik.home.season_hint_4", { season: t(`podokonnik.season.${calendarSeason()}`).toLowerCase() })
                : t(`podokonnik.home.season_hint_${m}`)}
            </small>
          </button>
        ))}
      </div>
      </div>
      )}

      <h2>{t("podokonnik.home.news")}</h2>
      <NoticeSlider />
      <p className={cs.hint} style={{ marginTop: 14 }}>
        <NavLink to="/extras">{t("podokonnik.nav.about")}</NavLink>
      </p>
    </div>
  );
}

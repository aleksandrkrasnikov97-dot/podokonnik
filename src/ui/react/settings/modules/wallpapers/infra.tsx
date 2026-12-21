// Подоконник: страница «Живые обои» — как в 5.x: текущие обои, фильтры-чипсы, сетка карточек и настройки.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { type Wallpaper, WallpaperKind } from "@seelen-ui/lib/types";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Button, Input, message, Modal, Select } from "antd";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { NavLink } from "react-router";

import {
  BUILTIN,
  catalog,
  catalogError,
  community,
  currentWallpaper,
  favorites,
  installAndApply,
  loadCatalog,
  loadCommunity,
  loadWallSeasons,
  patchWallSeasons,
  mb,
  nextWallpaper,
  patchWall,
  progress,
  reportCommunity,
  resourceId,
  rotation,
  seasonNow,
  setCommunityQuery,
  setRotation,
  toggleFavorite,
  wallConfig,
  wallSeasons,
  loadMonitors,
  monitorOwnCollection,
  monitors,
  resetMonitorWallpaper,
  wpTarget,
  type WpItem,
} from "./application.ts";
import { wallpapers } from "../../state/resources.ts";
import { getWallpaperSettings, patchWallpaperSettings } from "../resources/Wallpapers/application.ts";
import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";

import cs from "./index.module.css";
import { WallpaperExtras } from "../settingsmore/infra.tsx";
import { ModPanel, ShareDialog, useIsModerator } from "./community.tsx";
import { WeImportDialog } from "./weImport.tsx";

type Filter = "season" | "all" | "fav" | "catalog" | "community" | "s0" | "s1" | "s2" | "s3" | "mine";
const FILTERS: Filter[] = ["season", "all", "fav", "catalog", "community", "s0", "s1", "s2", "s3", "mine"];

function localThumb(w: Wallpaper): string | undefined {
  const f = w.thumbnailFilename ?? (w.type === WallpaperKind.Image ? w.filename : null);
  return f ? convertFileSrc(`${w.metadata.path}\\${f}`) : undefined;
}

export function WallpapersPage() {
  const { t, i18n } = useTranslation();
  const [filter, setFilter] = useState<Filter>(() => (localStorage.getItem("pk-wp-filter") as Filter) || "season");
  const [reportItem, setReportItem] = useState<WpItem | null>(null);
  const [sharing, setSharing] = useState(false);
  const [modView, setModView] = useState(false);
  const [weOpen, setWeOpen] = useState(false);
  const isMod = useIsModerator();
  const season = seasonNow();

  useEffect(() => {
    loadCatalog();
    loadWallSeasons();
    loadMonitors();
  }, []);
  useEffect(() => {
    try {
      localStorage.setItem("pk-wp-filter", filter);
    } catch {
      // ничего
    }
    if (filter === "community" && !community.value.loaded) loadCommunity();
  }, [filter]);

  const installedById = useMemo(() => new Map(wallpapers.value.map((w) => [w.id as string, w])), [wallpapers.value]);
  const withInstalled = (it: WpItem): WpItem => ({ ...it, installed: installedById.get(resourceId(it.source, it.id)) });

  const builtin = BUILTIN.map(withInstalled);
  const cat = (catalog.value ?? []).map(withInstalled);
  const comm = community.value.items.map(withInstalled);
  const knownIds = new Set([...builtin, ...cat, ...comm].map((x) => resourceId(x.source, x.id)));
  const mine: WpItem[] = wallpapers.value
    .filter((w) => !knownIds.has(w.id) && !w.id.startsWith("@user/pk-comm-"))
    .map((w) => ({
      key: `mine:${w.id}`,
      source: "mine",
      id: w.id,
      title: getResourceText(w.metadata.displayName, i18n.language),
      author: getResourceText(w.metadata.description, i18n.language),
      kind: w.type === WallpaperKind.Web ? "web" : w.type === WallpaperKind.Image ? "image" : "video",
      thumb: localThumb(w),
      installed: w,
    }));
  // скачанные из сообщества, которых нет в текущей выдаче, тоже показываем в «Все» и «Мои»
  const commInstalled: WpItem[] = wallpapers.value
    .filter((w) => w.id.startsWith("@user/pk-comm-") && !knownIds.has(w.id))
    .map((w) => ({
      key: `comm-local:${w.id}`,
      source: "mine",
      id: w.id,
      title: getResourceText(w.metadata.displayName, i18n.language),
      author: getResourceText(w.metadata.description, i18n.language),
      thumb: localThumb(w),
      installed: w,
    }));

  const base = [...builtin, ...cat];
  let list: WpItem[];
  switch (filter) {
    case "season":
      list = base.filter((x) => x.season === season);
      break;
    case "all":
      list = [...base, ...mine, ...commInstalled];
      break;
    case "fav":
      list = [...base, ...comm, ...mine, ...commInstalled].filter((x) => favorites.value.includes(x.key));
      break;
    case "catalog":
      list = cat;
      break;
    case "community":
      list = comm;
      break;
    case "mine":
      list = [...mine, ...commInstalled];
      break;
    default:
      list = base.filter((x) => x.season === Number(filter.slice(1)));
  }

  const current = currentWallpaper.value;
  const cfg = wallConfig.value;

  // для «Менять обои сами»: избранные скачанные, иначе все скачанные
  const allInstalled = [...base, ...comm, ...mine, ...commInstalled].filter((x) => x.installed);
  const favInstalled = allInstalled.filter((x) => favorites.value.includes(x.key));
  const pool = (favInstalled.length ? favInstalled : allInstalled).map((x) => x.installed!.id as string);

  const curSettings = current ? getWallpaperSettings(current.id) : undefined;
  // 6.1.4: картинка текущих обоев для экрана блокировки: сама картинка или обложка видео и живых обоев
  const lockPic = current ? lockScreenPicture(current) : null;
  const ws = wallSeasons.value;

  return (
    <>
      <div className={cs.toolbar}>
        <Button onClick={() => invoke(SeelenCommand.PodokonnikWallpaperAdd, { folder: false })}>
          <Icon iconName="TbPlus" /> {t("podokonnik.wp.add_file")}
        </Button>
        <Button onClick={() => invoke(SeelenCommand.PodokonnikWallpaperAdd, { folder: true })}>
          <Icon iconName="TbFolderPlus" /> {t("podokonnik.wp.add_folder")}
        </Button>
        <Button onClick={() => setWeOpen(true)}>
          <Icon iconName="TbDownload" /> {t("podokonnik.wp.from_we")}
        </Button>
        <Button onClick={() => invoke(SeelenCommand.PodokonnikStudioOpen).catch(() => {})}>
          <Icon iconName="TbBrush" /> {t("podokonnik.wp.studio")}
        </Button>
        <Button onClick={() => invoke(SeelenCommand.PodokonnikWallpapersFolder)}>
          <Icon iconName="TbFolder" /> {t("podokonnik.wp.folder")}
        </Button>
        <NavLink to={`/widget?${new URLSearchParams({ id: "@seelen/wallpaper-manager" })}`} className={cs.link}>
          {t("podokonnik.wp.advanced")} <Icon iconName="TbChevronRight" />
        </NavLink>
      </div>

      {monitors.value.length > 1 && (
        <div className={cs.chips} data-monitors="">
          <button aria-pressed={wpTarget.value === ""} onClick={() => (wpTarget.value = "")}>
            <Icon iconName="TbDevices" /> {t("podokonnik.wp.mon_all")}
          </button>
          {monitors.value.map((m, i) => (
            <button key={m.id} aria-pressed={wpTarget.value === m.id} onClick={() => (wpTarget.value = m.id)}>
              <Icon iconName="TbDeviceDesktop" /> {t("podokonnik.wp.mon_n", { n: i + 1 })}
              {m.isPrimary ? ` · ${t("podokonnik.wp.mon_main")}` : ""}
              {monitorOwnCollection(m.id) ? " ★" : ""}
            </button>
          ))}
        </div>
      )}

      <div className={cs.current}>
        <div className={cs.curThumb}>
          {current && localThumb(current) && <img src={localThumb(current)} alt="" />}
        </div>
        <div className={cs.curTxt}>
          {current
            ? (
              <>
                <b>{getResourceText(current.metadata.displayName, i18n.language)}</b>
                <small>{t("podokonnik.wp.on_d")}</small>
              </>
            )
            : (
              <>
                <b>{t("podokonnik.wp.off_title")}</b>
                <small>{t("podokonnik.wp.off_d")}</small>
              </>
            )}
        </div>
        {wpTarget.value && monitorOwnCollection(wpTarget.value) && (
          <Button onClick={() => resetMonitorWallpaper(wpTarget.value)}>{t("podokonnik.wp.mon_same")}</Button>
        )}
        {cfg?.enabled && current && !wpTarget.value && (
          <Button
            onClick={() => {
              patchWall({ enabled: false });
            }}
          >
            {t("podokonnik.wp.turn_off")}
          </Button>
        )}
      </div>

      <div className={cs.chips}>
        {FILTERS.map((f) => (
          <button key={f} aria-pressed={filter === f} onClick={() => setFilter(f)}>
            {f.startsWith("s") && f !== "season" ? t(`podokonnik.wp.${f}`) : t(`podokonnik.wp.f_${f}`)}
          </button>
        ))}
      </div>

      {filter === "community" && (
        <div className={cs.commBar}>
          <Button type="primary" onClick={() => setSharing(true)}>
            <Icon iconName="TbUpload" /> {t("podokonnik.comm.share_btn")}
          </Button>
          {isMod && (
            <Button onClick={() => setModView(!modView)}>
              {modView ? t("podokonnik.comm.normal_view") : t("podokonnik.comm.mod_btn")}
            </Button>
          )}
        </div>
      )}
      {filter === "community" && modView && isMod && <ModPanel />}
      {filter === "community" && !(modView && isMod) && (
        <div className={cs.commBar}>
          <Input.Search
            allowClear
            placeholder={t("podokonnik.wp.search")}
            defaultValue={community.value.q}
            onSearch={(q) => setCommunityQuery({ q })}
          />
          <PkSeg
            value={community.value.sort}
            options={[
              { value: "new" as const, label: t("podokonnik.wp.new") },
              { value: "top" as const, label: t("podokonnik.wp.top") },
            ]}
            onChange={(sort) => setCommunityQuery({ sort })}
          />
        </div>
      )}
      {filter === "community" && community.value.spare && <p className={cs.note}>{t("podokonnik.wp.spare")}</p>}

      {((filter === "community" && community.value.error) || (filter === "catalog" && catalogError.value)) && (
        <p className={cs.note}>
          {t("podokonnik.wp.net_error")}{" "}
          <a onClick={() => (filter === "community" ? loadCommunity() : loadCatalog())}>{t("podokonnik.wp.retry")}</a>
        </p>
      )}

      {list.length === 0 && !(filter === "community" && community.value.loading) && (
        <p className={cs.empty}>
          {filter === "fav"
            ? t("podokonnik.wp.empty_fav")
            : filter === "mine"
            ? t("podokonnik.wp.empty_mine")
            : t("podokonnik.wp.empty")}
        </p>
      )}

      <div className={cs.grid} hidden={filter === "community" && modView && isMod}>
        {list.map((it) => (
          <Card
            key={it.key}
            item={it}
            isCurrent={!!current && it.installed?.id === current.id}
            onReport={it.source === "community" && !community.value.spare ? () => setReportItem(it) : undefined}
          />
        ))}
      </div>

      {filter === "community" && (
        <div className={cs.more}>
          {community.value.loading
            ? <span>{t("podokonnik.wp.loading")}</span>
            : community.value.items.length < community.value.total && !community.value.spare && (
              <Button onClick={() => loadCommunity(true)}>{t("podokonnik.wp.more")}</Button>
            )}
        </div>
      )}

      <PkH2>{t("podokonnik.wp.settings")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.wp.enabled")} desc={t("podokonnik.wp.enabled_d")}>
          <PkSwitch value={!!cfg?.enabled} onChange={(enabled) => patchWall({ enabled })} />
        </PkRow>
        {ws && (
          <PkRow title={t("podokonnik.wp.follow")} desc={t("podokonnik.wp.follow_d")}>
            <PkSwitch value={ws.followSeason} onChange={(followSeason) => patchWallSeasons({ followSeason })} />
          </PkRow>
        )}
        {ws?.followSeason && (
          <div className={cs.seasons}>
            <div className={cs.seasonsTxt}>
              <b>{t("podokonnik.wp.own")}</b>
              <small>{t("podokonnik.wp.own_d")}</small>
            </div>
            {[0, 1, 2, 3].map((s) => (
              <label key={s}>
                <span>{t(`podokonnik.wp.s${s}`)}</span>
                <Select
                  value={ws.bySeason[s] ?? ""}
                  popupMatchSelectWidth={false}
                  options={[
                    { value: "", label: t("podokonnik.wp.builtin_pick") },
                    ...allInstalled.map((x) => ({ value: x.installed!.id as string, label: x.title })),
                  ]}
                  onChange={(v: string) => {
                    const bySeason = [...ws.bySeason];
                    bySeason[s] = v || null;
                    patchWallSeasons({ bySeason });
                  }}
                />
              </label>
            ))}
          </div>
        )}
        {ws && (
          <PkRow title={t("podokonnik.wp.tod_tint")} desc={t("podokonnik.wp.tod_tint_d")}>
            <PkSwitch value={ws.todTint} onChange={(todTint) => patchWallSeasons({ todTint })} />
          </PkRow>
        )}
        {ws && (
          <PkRow title={t("podokonnik.wp.tod")} desc={t("podokonnik.wp.tod_d")}>
            <PkSwitch value={ws.followTod} onChange={(followTod) => patchWallSeasons({ followTod })} />
          </PkRow>
        )}
        {ws?.followTod && (
          <div className={cs.seasons}>
            <div className={cs.seasonsTxt}>
              <b>{t("podokonnik.wp.tod_own")}</b>
              <small>{t("podokonnik.wp.tod_own_d")}</small>
            </div>
            {[0, 1, 2, 3].map((p) => (
              <label key={p}>
                <span>{t(`podokonnik.wp.t${p}`)}</span>
                <Select
                  value={ws.byTod[p] ?? ""}
                  popupMatchSelectWidth={false}
                  options={[
                    { value: "", label: t("podokonnik.wp.tod_none") },
                    ...allInstalled.map((x) => ({ value: x.installed!.id as string, label: x.title })),
                  ]}
                  onChange={(v: string) => {
                    const byTod = [...ws.byTod];
                    byTod[p] = v || null;
                    patchWallSeasons({ byTod });
                  }}
                />
              </label>
            ))}
          </div>
        )}
        {ws && (
          <PkRow title={t("podokonnik.wp.scene_fit")} desc={t("podokonnik.wp.scene_fit_d")}>
            <PkSeg
              value={ws.sceneFit}
              options={[0, 1, 2, 3].map((v) => ({ value: v, label: t(`podokonnik.wp.fit_${v}`) }))}
              onChange={(sceneFit) => patchWallSeasons({ sceneFit })}
            />
          </PkRow>
        )}
        <PkRow title={t("podokonnik.wp.rotate")} desc={t("podokonnik.wp.rotate_d")}>
          <PkSeg
            value={rotation.value}
            options={[0, 300, 900, 1800, 3600, 10800].map((v) => ({
              value: v,
              label: t(`podokonnik.wp.r${v / 60}`),
            }))}
            onChange={(v) => setRotation(v, pool)}
          />
        </PkRow>
        <PkRow title={t("podokonnik.wp.random")} desc={t("podokonnik.wp.random_d")} off={rotation.value === 0}>
          <PkSwitch value={!!cfg?.randomize} onChange={(randomize) => patchWall({ randomize })} />
        </PkRow>
        <PkRow title={t("podokonnik.wp.next")} desc={t("podokonnik.wp.next_d")} off={rotation.value === 0}>
          <Button onClick={() => nextWallpaper()}>{t("podokonnik.wp.next_btn")}</Button>
        </PkRow>
        <PkRow title={t("podokonnik.wp.sound")} desc={t("podokonnik.wp.sound_d")} off={!current}>
          <PkSwitch
            value={!!current && curSettings?.muted === false}
            onChange={(on) => current && patchWallpaperSettings(current.id, { muted: !on })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.wp.mouse")} desc={t("podokonnik.wp.mouse_d")}>
          <PkRange
            value={cfg?.mouseFollow ?? 100}
            min={0}
            max={200}
            step={10}
            onChange={(mouseFollow) => patchWall({ mouseFollow })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.wp.lock")} desc={t("podokonnik.wp.lock_d")} off={!lockPic}>
          <Button
            disabled={!lockPic}
            onClick={() =>
              lockPic &&
              invoke(SeelenCommand.PodokonnikSetLockScreen, { path: lockPic })
                .then(() => message.success(t("podokonnik.wp.lock_ok")))
                .catch((e) => message.error(t("podokonnik.wp.lock_fail") + " " + String(e)))}
          >
            {t("podokonnik.wp.lock_btn")}
          </Button>
        </PkRow>
        <PkRow title={t("podokonnik.wp.accent")} desc={t("podokonnik.wp.accent_d")}>
          <PkSwitch value={!!cfg?.useAccentColor} onChange={(useAccentColor) => patchWall({ useAccentColor })} />
        </PkRow>
        <PkRow title={t("podokonnik.wp.pause")} desc={t("podokonnik.wp.pause_d")}>
          <PkSeg
            value={cfg ? (cfg.coveragePauseThreshold <= 0.6 ? 0.5 : cfg.coveragePauseThreshold <= 0.85 ? 0.75 : 0.95) : 0.95}
            options={[0.5, 0.75, 0.95].map((v) => ({ value: v, label: t(`podokonnik.wp.p${Math.round(v * 100)}`) }))}
            onChange={(coveragePauseThreshold) => patchWall({ coveragePauseThreshold })}
          />
        </PkRow>
      </PkGroup>

      <WallpaperExtras />

      <Modal
        open={!!reportItem}
        title={t("podokonnik.wp.report_title")}
        footer={null}
        centered
        onCancel={() => setReportItem(null)}
      >
        <div className={cs.reasons}>
          {["nsfw", "violence", "copyright", "broken", "other"].map((r) => (
            <Button
              key={r}
              onClick={async () => {
                const it = reportItem;
                setReportItem(null);
                if (!it) return;
                try {
                  await reportCommunity(it.id, r);
                  message.success(t("podokonnik.wp.report_ok"));
                } catch {
                  message.error(t("podokonnik.wp.report_fail"));
                }
              }}
            >
              {t(`podokonnik.wp.why_${r}`)}
            </Button>
          ))}
        </div>
      </Modal>
      <ShareDialog
        open={sharing}
        mine={mine.filter((m) => !m.id.startsWith("@user/pk-bi-"))}
        onClose={() => setSharing(false)}
      />
      <WeImportDialog open={weOpen} onClose={() => setWeOpen(false)} />
    </>
  );
}

function Card({ item, isCurrent, onReport }: { item: WpItem; isCurrent: boolean; onReport?: () => void }) {
  const { t } = useTranslation();
  const st = progress.value[item.key];
  const fav = favorites.value.includes(item.key);
  // сцены Wallpaper Engine играет свой проигрыватель сцен (как в 5.x)
  const unsupported = false;

  let badge: string | null = null;
  if (isCurrent) badge = t("podokonnik.wp.current");
  else if (st === "loading") badge = t("podokonnik.wp.downloading");
  else if (st === "error") badge = t("podokonnik.wp.error");
  else if (unsupported) badge = t("podokonnik.wp.scene");
  else if (item.installed) badge = t("podokonnik.wp.downloaded");
  else if (item.size) badge = mb(item.size);

  const sub = [
    item.official ? t("podokonnik.comm.official") : "",
    item.author,
    item.license,
    item.downloads ? `↓ ${item.downloads}` : "",
  ].filter(Boolean).join(" · ");

  return (
    <div
      className={cs.card}
      data-current={isCurrent ? "" : undefined}
      data-off={unsupported ? "" : undefined}
      onClick={() => !unsupported && installAndApply(item)}
    >
      <div className={cs.thumb}>
        {item.thumb && <img src={item.thumb} alt="" loading="lazy" />}
        {badge && <span className={cs.badge} data-kind={isCurrent ? "current" : st}>{badge}</span>}
        {item.kind === "web" && <span className={cs.kind}>{t("podokonnik.wp.web")}</span>}
        {item.kind === "scene" && <span className={cs.kind}>{t("podokonnik.wp.scene_kind")}</span>}
        <div className={cs.actions}>
          {onReport && (
            <button
              title={t("podokonnik.wp.report")}
              onClick={(e) => {
                e.stopPropagation();
                onReport();
              }}
            >
              <Icon iconName="TbFlag" />
            </button>
          )}
          <button
            title={t("podokonnik.wp.fav")}
            aria-pressed={fav}
            onClick={(e) => {
              e.stopPropagation();
              toggleFavorite(item.key);
            }}
          >
            {fav ? "★" : "☆"}
          </button>
        </div>
        {st === "loading" && <div className={cs.bar} />}
      </div>
      <b>{item.title}</b>
      <small>{sub || " "}</small>
    </div>
  );
}

/** 6.1.4: картинка для экрана блокировки — картинка обоев или обложка видео и живых обоев (null — нет) */
/** что поставить на экран блокировки: картинку обоев; у видео — сам ролик (программа возьмёт из него кадр в
 * полном размере), у живых — их страницу (программа найдёт самую крупную картинку-превью рядом) */
function lockScreenPicture(w: Wallpaper): string | null {
  const dir = w.metadata.path;
  if (!dir) return null;
  const file = w.filename || w.thumbnailFilename;
  return file ? `${dir}\\${file}` : null;
}

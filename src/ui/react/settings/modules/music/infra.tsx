// Подоконник: «Музыка» как в 5.x — проигрыватель, подборки по сезонам, своя музыка, радио, таймер сна.
import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import type { PodokonnikMusicSettings, PodokonnikMusicState } from "@seelen-ui/lib/types";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, Input, Slider } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";
import { saveSettings, settings } from "../../state/mod.ts";

import cs from "./index.module.css";

const act = (action: string, index = 0) => invoke(SeelenCommand.PodokonnikMusicAction, { action, index });

const mmss = (v: number) => {
  const sec = Math.max(0, Math.floor(v));
  return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, "0")}`;
};

/** 6.1.4: «Музыкальный остров» вверху экрана (виджет @seelen/podokonnik-island, по умолчанию выключен) */
const ISLAND = "@seelen/podokonnik-island";
function IslandRow() {
  const { t } = useTranslation();
  const byWidget = settings.value.byWidget as Record<string, { enabled?: boolean } | undefined>;
  const on = byWidget[ISLAND]?.enabled === true;
  const set = (enabled: boolean) => {
    settings.value = {
      ...settings.value,
      byWidget: { ...settings.value.byWidget, [ISLAND]: { ...byWidget[ISLAND], enabled } } as typeof settings.value.byWidget,
    };
    saveSettings().catch(() => {});
  };
  return (
    <PkRow title={t("podokonnik.mus.island")} desc={t("podokonnik.mus.island_d")}>
      <PkSwitch value={on} onChange={set} />
    </PkRow>
  );
}

/** 6.1.4: окно с песней (всплывашка при смене трека) висит, пока трек играет — настройка виджета @seelen/flyouts */
const FLYOUTS = "@seelen/flyouts";
function SongWindowRow() {
  const { t } = useTranslation();
  const byWidget = settings.value.byWidget as Record<string, Record<string, unknown> | undefined>;
  const fl = byWidget[FLYOUTS] ?? {};
  const on = fl.mediaWholeTrack === true && fl.showMediaPlayerChange !== false && fl.enabled !== false;
  const set = (v: boolean) => {
    const next = v ? { ...fl, mediaWholeTrack: true, showMediaPlayerChange: true, enabled: true } : { ...fl, mediaWholeTrack: false };
    settings.value = {
      ...settings.value,
      byWidget: { ...settings.value.byWidget, [FLYOUTS]: next } as typeof settings.value.byWidget,
    };
    saveSettings().catch(() => {});
  };
  return (
    <PkRow title={t("podokonnik.mus.song_window")} desc={t("podokonnik.mus.song_window_d")}>
      <PkSwitch value={on} onChange={set} />
    </PkRow>
  );
}

/** 6.1.4: полоса перемотки своей мелодии — позицию спрашиваем раз в секунду, пока страница открыта */
function SeekBar() {
  const [time, setTime] = useState<[number, number]>([0, 0]);
  const [drag, setDrag] = useState<number | null>(null);

  useEffect(() => {
    let alive = true;
    const tick = () =>
      invoke(SeelenCommand.PodokonnikMusicTime)
        .then((v) => alive && setTime([v[0] ?? 0, v[1] ?? 0]))
        .catch(() => {});
    tick();
    const id = setInterval(tick, 1000);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);

  const [pos, dur] = time;
  if (dur <= 0) return null;
  const shown = drag ?? pos;
  return (
    <div className={cs.seek}>
      <span>{mmss(shown)}</span>
      <Slider
        min={0}
        max={Math.floor(dur)}
        value={Math.min(Math.floor(shown), Math.floor(dur))}
        tooltip={{ formatter: (v) => mmss(v ?? 0) }}
        onChange={(v) => setDrag(v)}
        onChangeComplete={(v) => {
          setDrag(null);
          setTime([v, dur]);
          act("seek", Math.round(v));
        }}
      />
      <span>{mmss(dur)}</span>
    </div>
  );
}

export function MusicPage() {
  const { t } = useTranslation();
  const [st, setSt] = useState<PodokonnikMusicState | null>(null);
  const [vol, setVol] = useState<number | null>(null);
  const [url, setUrl] = useState("");

  useEffect(() => {
    invoke(SeelenCommand.PodokonnikMusicGet).then((s) => {
      setSt(s);
      setUrl(s.settings.radioUrl);
    });
    const un = subscribe(SeelenEvent.PodokonnikMusicChanged, ({ payload }) => setSt(payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  if (!st) return null;
  const s = st.settings;
  const patch = (p: Partial<PodokonnikMusicSettings>) => {
    const settings = { ...s, ...p };
    setSt({ ...st, settings });
    invoke(SeelenCommand.PodokonnikMusicSet, { settings });
  };

  const playing = s.radioOn || s.on;
  const sub = st.status
    ? t(`podokonnik.mus.st_${st.status}`, { defaultValue: "" })
    : playing
    ? ""
    : t("podokonnik.mus.off_d");

  return (
    <>
      <div className={cs.player}>
        <button className={cs.play} aria-pressed={playing} onClick={() => act("toggle")} title={t("podokonnik.mus.play")}>
          <Icon iconName={playing ? "TbPlayerPauseFilled" : "TbPlayerPlayFilled"} />
        </button>
        <div className={cs.now}>
          <b>{st.title || t("podokonnik.mus.off")}</b>
          <small>{sub || " "}</small>
        </div>
        <Button onClick={() => act("prev")} title={t("podokonnik.mus.prev")}>
          <Icon iconName="TbPlayerSkipBackFilled" />
        </Button>
        <Button onClick={() => act("next")}>
          <Icon iconName="TbPlayerSkipForwardFilled" /> {t("podokonnik.mus.next")}
        </Button>
        <Button
          type={s.repeat || s.repeatOne ? "primary" : "default"}
          onClick={() =>
            // по кругу: выкл → вся подборка → одна мелодия → выкл
            patch(
              s.repeatOne
                ? { repeat: false, repeatOne: false }
                : s.repeat
                ? { repeat: true, repeatOne: true }
                : { repeat: true, repeatOne: false },
            )}
          title={t(s.repeatOne ? "podokonnik.mus.repeat_one_d" : "podokonnik.mus.repeat_d")}
        >
          <Icon iconName={s.repeatOne ? "TbRepeatOnce" : "TbRepeat"} />{" "}
          {t(s.repeatOne ? "podokonnik.mus.repeat_one" : "podokonnik.mus.repeat")}
        </Button>
      </div>
      {s.on && !s.radioOn && <SeekBar />}

      <PkGroup>
        <PkRow title={t("podokonnik.mus.volume")}>
          <PkRange
            value={vol ?? s.volume}
            onChange={setVol}
            onChangeComplete={(volume) => {
              setVol(null);
              patch({ volume });
            }}
          />
        </PkRow>
        <PkRow title={t("podokonnik.mus.follow")} desc={t("podokonnik.mus.follow_d")}>
          <PkSwitch value={s.followSeason} onChange={(followSeason) => patch({ followSeason })} />
        </PkRow>
        <PkRow title={t("podokonnik.mus.always")} desc={t("podokonnik.mus.always_d")}>
          <PkSwitch value={s.alwaysPlay} onChange={(alwaysPlay) => patch({ alwaysPlay })} />
        </PkRow>
        {!s.alwaysPlay && (
          <PkRow title={t("podokonnik.mus.pause_fs")} desc={t("podokonnik.mus.pause_fs_d")}>
            <PkSwitch value={s.pauseFullscreen} onChange={(pauseFullscreen) => patch({ pauseFullscreen })} />
          </PkRow>
        )}
        {!s.alwaysPlay && (
          <PkRow title={t("podokonnik.mus.desktop_only")} desc={t("podokonnik.mus.desktop_only_d")}>
            <PkSwitch value={s.desktopOnly} onChange={(desktopOnly) => patch({ desktopOnly })} />
          </PkRow>
        )}
        <IslandRow />
        <SongWindowRow />
      </PkGroup>

      <PkH2>{t("podokonnik.mus.radio")}</PkH2>
      <PkGroup>
        <PkRow
          title={s.radioOn ? st.title : t("podokonnik.mus.radio_off")}
          desc={s.radioOn
            ? (st.status === "radio_error" ? t("podokonnik.mus.st_radio_error") : t("podokonnik.mus.radio_on_d"))
            : t("podokonnik.mus.radio_off_d")}
        >
          {s.radioOn && <Button onClick={() => act("stop")}>{t("podokonnik.mus.stop")}</Button>}
        </PkRow>
        <PkRow title={t("podokonnik.mus.own")} desc={t("podokonnik.mus.own_d")}>
          <div className={cs.url}>
            <Input value={url} placeholder="https://…" onChange={(e) => setUrl((e.target as HTMLInputElement).value)} />
            <Button
              disabled={!/^https?:\/\/\S+$/i.test(url.trim())}
              onClick={async () => {
                await invoke(SeelenCommand.PodokonnikMusicSet, { settings: { ...s, radioUrl: url.trim() } });
                act("radio", -1);
              }}
            >
              {t("podokonnik.mus.play_btn")}
            </Button>
          </div>
        </PkRow>
        <PkRow
          title={t("podokonnik.mus.sleep")}
          desc={st.sleepLeft > 0 ? t("podokonnik.mus.sleep_left", { n: st.sleepLeft }) : t("podokonnik.mus.sleep_d")}
        >
          <PkSeg
            value={s.sleepMin}
            options={[0, 15, 30, 60, 90].map((v) => ({ value: v, label: t(`podokonnik.mus.sl_${v}`) }))}
            onChange={(sleepMin) => patch({ sleepMin })}
          />
        </PkRow>
      </PkGroup>
      <div className={cs.stations}>
        {st.stations.map((x, i) => (
          <button
            key={i}
            className={cs.station}
            aria-pressed={s.radioOn && s.radioStation === i}
            onClick={() => (s.radioOn && s.radioStation === i ? act("stop") : act("radio", i))}
          >
            <Icon iconName={s.radioOn && s.radioStation === i ? "TbPlayerPauseFilled" : "TbRadio"} />
            <span>
              <b>{x.name}</b>
              <small>{x.desc}</small>
            </span>
          </button>
        ))}
      </div>

      <PkH2>{t("podokonnik.mus.playlists")}</PkH2>
      <div className={cs.tabs}>
        {[0, 1, 2, 3, 4].map((pl) => (
          <button key={pl} aria-pressed={s.playlist === pl} onClick={() => act("playlist", pl)}>
            {t(`podokonnik.mus.pl_${pl}`)}
            {pl === st.season && pl < 4 ? " ·" : ""}
          </button>
        ))}
      </div>
      {s.playlist === 4 && (
        <div className={cs.myActions}>
          <Button onClick={() => act("add_files")}>
            <Icon iconName="TbPlus" /> {t("podokonnik.mus.add_files")}
          </Button>
          <Button onClick={() => act("add_folder")}>
            <Icon iconName="TbFolderPlus" /> {t("podokonnik.mus.add_folder")}
          </Button>
          <small>mp3, wav, wma, m4a, aac, ogg, flac</small>
        </div>
      )}
      <PkGroup>
        {st.tracks.length === 0 && <PkRow title={t("podokonnik.mus.empty")} desc={t("podokonnik.mus.empty_d")} />}
        {st.tracks.map((tr, i) => {
          const cur = s.on && !s.radioOn && s.track === i;
          return (
            <div key={i} className={cs.track} data-current={cur ? "" : undefined} onClick={() => act("track", i)}>
              <span className={cs.num}>{cur ? <Icon iconName="TbVolume" /> : i + 1}</span>
              <span className={cs.tname}>{tr.name}</span>
              {!tr.ready && s.playlist < 4 && <small>{t("podokonnik.mus.not_downloaded")}</small>}
              {s.playlist === 4 && (
                <button
                  className={cs.remove}
                  title={t("podokonnik.mus.remove")}
                  onClick={(e) => {
                    e.stopPropagation();
                    act("remove", i);
                  }}
                >
                  <Icon iconName="TbX" />
                </button>
              )}
            </div>
          );
        })}
      </PkGroup>
      {s.playlist < 4 && <p className={cs.credit}>{t("podokonnik.mus.credit")}</p>}
    </>
  );
}

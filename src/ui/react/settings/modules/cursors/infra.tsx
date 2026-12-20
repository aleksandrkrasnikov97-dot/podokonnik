// Подоконник: «Курсоры» как в 5.x — след за мышкой, курсор по сезону, размер, 60 наборов.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { PodokonnikCursorState } from "@seelen-ui/lib/types";
import { Button, message } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { CURSOR_PACKS } from "./data.ts";
import { WebCursors } from "./web.tsx";
import { fxSettings, loadFxSettings, patchFxSettings } from "../podokonnik/application.ts";
import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";

import cs from "./index.module.css";
import { FavCell } from "../shared/FavCell.tsx";
import fcs from "../shared/favorites.module.css";
import { type Fav, favorites, isFavorite, loadFavorites, toggleFavorite } from "../shared/favorites.ts";

const SEASON_IDS = ["bibata-modern-ice", "bibata-pink", "bibata-rainbow-modern", "bibata-modern-amber"];
const CATS = [...new Set(CURSOR_PACKS.map((p) => p.cat)), "web"];
const CAT_KEYS: Record<string, string> = {
  "Простые": "simple",
  "Неон": "neon",
  "Милые": "cute",
  "Ретро": "retro",
  "Пиксельные": "pixel",
  "Как на Mac": "mac",
  "Анимированные": "animated",
  "Стекло": "glass",
  web: "web",
};

function seasonNow() {
  const m = new Date().getMonth();
  return m === 11 || m < 2 ? 0 : m < 5 ? 1 : m < 8 ? 2 : 3;
}

function kb(n: number) {
  return n >= 1048576 ? (n / 1048576).toFixed(1) + " МБ" : Math.max(1, Math.round(n / 1024)) + " КБ";
}

export function CursorsPage() {
  const { t } = useTranslation();
  const [st, setSt] = useState<PodokonnikCursorState | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [size, setSize] = useState<number | null>(null);

  const refresh = async () => setSt(await invoke(SeelenCommand.PodokonnikGetCursors));
  useEffect(() => {
    refresh();
    loadFxSettings();
    loadFavorites();
  }, []);

  const fx = fxSettings.value;
  const mode = fx?.seasonMode ?? 4;
  const season = mode >= 0 && mode < 4 ? mode : seasonNow();
  const wanted = (st ? (st.settings.season ? SEASON_IDS[season] : st.settings.pack) : "") ?? "";
  const [cat, setCat] = useState<string>(() =>
    wanted.startsWith("web-") ? "web" : CURSOR_PACKS.find((p) => p.id === wanted)?.cat ?? CATS[0]!
  );

  async function pick(season: boolean, pack: string, packName = st?.settings.packName ?? "") {
    if (!st) return;
    const settings = { ...st.settings, season, pack, packName };
    setSt({ ...st, settings });
    setBusy(season ? SEASON_IDS[seasonNow()]! : pack);
    try {
      await invoke(SeelenCommand.PodokonnikSetCursors, { settings });
    } catch {
      message.error(t("podokonnik.cur.fail"));
    }
    setBusy(null);
    refresh();
  }

  const favs = favorites("cursors");

  /** карточка своего набора (из каталога программы) */
  const packCard = (p: (typeof CURSOR_PACKS)[number]) => (
    <FavCell key={p.id} on={isFavorite("cursors", p.id)} onToggle={() => toggleFavorite("cursors", { id: p.id })}>
      <button
        className={cs.pack}
        aria-pressed={p.id === wanted}
        data-loading={busy === p.id ? "" : undefined}
        title={`${p.name}\n${t("podokonnik.cur.author")}: ${p.author}\n${t("podokonnik.cur.license")}: ${p.license}\n${kb(p.size)}`}
        onClick={() => pick(false, p.id)}
      >
        <span className={cs.pics}>
          {p.img.map((src, i) => <img key={i} src={src} alt="" />)}
        </span>
        <span className={cs.nm}>{p.name}</span>
        <small>
          {busy === p.id
            ? t("podokonnik.cur.loading")
            : SEASON_IDS.includes(p.id)
            ? t("podokonnik.cur.for_season")
            : " "}
        </small>
      </button>
    </FavCell>
  );

  /** карточка набора из интернета, отмеченного звёздочкой (каталог для неё не нужен) */
  const favWebCard = (f: Fav) => (
    <FavCell key={f.id} on onToggle={() => toggleFavorite("cursors", f)}>
      <button
        className={cs.pack}
        aria-pressed={f.id === wanted}
        data-loading={busy === f.id ? "" : undefined}
        title={f.name ?? f.id}
        onClick={() => pick(false, f.id, f.name ?? "")}
      >
        <span className={cs.pics}>
          {(f.pics ?? []).map((src, i) => (
            <img key={i} className={cs.web} src={src} alt="" loading="lazy" onError={(e) => (e.target as HTMLElement).remove()} />
          ))}
        </span>
        <span className={cs.nm}>{f.name ?? f.id}</span>
        <small>{busy === f.id ? t("podokonnik.cur.loading") : f.sub ?? " "}</small>
      </button>
    </FavCell>
  );

  const name = (id: string) =>
    CURSOR_PACKS.find((p) => p.id === id)?.name ?? ((id.startsWith("web-") && st?.settings.packName) || id);

  return (
    <>
      <PkH2>{t("podokonnik.cur.mouse")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.cur.trail")} desc={t("podokonnik.cur.trail_d")}>
          <PkSeg
            value={fx?.cursorTrail ?? 0}
            options={[0, 1, 2, 3, 4].map((v) => ({ value: v, label: t(`podokonnik.cur.trail_${v}`) }))}
            onChange={(cursorTrail) => patchFxSettings({ cursorTrail })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.cur.season")} desc={t("podokonnik.cur.season_d")}>
          <PkSwitch value={!!st?.settings.season} onChange={(on) => st && pick(on, st.settings.pack)} />
        </PkRow>
        <PkRow title={t("podokonnik.cur.size")} desc={t("podokonnik.cur.size_d")}>
          <PkRange
            min={1}
            max={15}
            unit=""
            value={size ?? st?.size ?? 1}
            onChange={(v) => setSize(v)}
            onChangeComplete={async (v) => {
              await invoke(SeelenCommand.PodokonnikSetCursorSize, { size: v });
              setSize(null);
              refresh();
            }}
            format={(v) => `${32 + 16 * (v - 1)} ${t("podokonnik.cur.px")}`}
          />
        </PkRow>
        <PkRow title={t("podokonnik.cur.shake")} desc={t("podokonnik.cur.shake_d")}>
          <PkSwitch
            value={!!st?.settings.shake}
            onChange={(shake) => {
              if (!st) return;
              const settings = { ...st.settings, shake };
              setSt({ ...st, settings });
              invoke(SeelenCommand.PodokonnikSetCursors, { settings }).catch(() => {});
            }}
          />
        </PkRow>
        <PkRow
          title={t("podokonnik.cur.std")}
          desc={wanted
            ? t("podokonnik.cur.now", { name: name(wanted) }) + (busy === wanted ? ` (${t("podokonnik.cur.loading")})` : "")
            : t("podokonnik.cur.std_d")}
        >
          <Button disabled={!wanted} onClick={() => pick(false, "")}>
            {t("podokonnik.cur.std_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.cur.packs")}</PkH2>
      <div className={cs.cats}>
        <button aria-pressed={cat === "fav"} onClick={() => setCat("fav")}>
          {t("podokonnik.fav.tab")}
          {favs.length ? ` · ${favs.length}` : ""}
        </button>
        {CATS.map((c) => (
          <button key={c} aria-pressed={c === cat} onClick={() => setCat(c)}>
            {t(`podokonnik.cur.cat_${CAT_KEYS[c] ?? "simple"}`)}
          </button>
        ))}
      </div>
      {cat === "web" && <WebCursors wanted={wanted} busy={busy} onPick={(id, nm) => pick(false, id, nm)} />}
      {cat === "fav" && !favs.length && <p className={fcs.empty}>{t("podokonnik.fav.empty")}</p>}
      <div className={cs.grid} hidden={cat === "web"}>
        {cat === "fav"
          ? favs.map((f) => {
            const p = CURSOR_PACKS.find((x) => x.id === f.id);
            return p ? packCard(p) : favWebCard(f);
          })
          : CURSOR_PACKS.filter((p) => p.cat === cat).map(packCard)}
      </div>
    </>
  );
}

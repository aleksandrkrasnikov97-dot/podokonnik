// Подоконник: «Значки» как в 5.x — паки значков для папок, «Этого компьютера», Корзины и ярлыков программ и игр.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { PodokonnikIconSettings, PodokonnikIconState } from "@seelen-ui/lib/types";
import { Button, Progress } from "antd";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRow, PkSwitch } from "../../components/pk/index.tsx";

import cs from "./index.module.css";
import { WebThemes } from "./web.tsx";
import { FavCell } from "../shared/FavCell.tsx";
import fcs from "../shared/favorites.module.css";
import { type Fav, favorites, isFavorite, loadFavorites, toggleFavorite } from "../shared/favorites.ts";
import { errText } from "../podokonnik/application.ts";

const SITE = "https://aleksandrkrasnikov97-dot.github.io/podokonnik/icons/";

interface Pack {
  id: string;
  name: string;
  nameEn: string;
  author: string;
  license: string;
  url: string;
  icons: number;
  apps: number;
  games: number;
  family: string;
  color: string;
}

let cache: { packs: Pack[]; previews: Record<string, string> } | null = null;

async function loadCatalog() {
  if (cache) return cache;
  const [cat, prev] = await Promise.all([
    fetch(SITE + "catalog.txt", { cache: "no-store" }).then((r) => r.text()),
    fetch(SITE + "previews.txt").then((r) => (r.ok ? r.text() : "")).catch(() => ""),
  ]);
  const packs: Pack[] = cat
    .split("\n")
    .filter((l) => l.startsWith("pack\t"))
    .map((l) => {
      const f = l.replace(/\r$/, "").split("\t");
      return {
        id: f[1]!,
        name: f[2]!,
        nameEn: f[3]!,
        author: f[4]!,
        license: f[5]!,
        url: f[6]!,
        icons: +f[7]! || 0,
        apps: +f[8]! || 0,
        games: +f[9]! || 0,
        family: f[10] || f[1]!,
        color: f[11] || "#888",
      };
    });
  const previews: Record<string, string> = {};
  for (const line of prev.split("\n")) {
    const t = line.indexOf("\t");
    if (t > 0) previews[line.slice(0, t)] = "data:image/png;base64," + line.slice(t + 1).trim();
  }
  cache = { packs, previews };
  return cache;
}

export function IconsPage() {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<PodokonnikIconState | null>(null);
  const [cat, setCat] = useState<typeof cache>(cache);
  const [err, setErr] = useState(false);
  const [family, setFamily] = useState<string>("all");

  const refresh = async () => setSt(await invoke(SeelenCommand.PodokonnikGetIcons));
  useEffect(() => {
    refresh();
    loadCatalog().then(setCat).catch(() => setErr(true));
    loadFavorites();
  }, []);
  // пока ставим — обновляем ход
  useEffect(() => {
    if (!st?.busy) return;
    const id = setInterval(refresh, 500);
    return () => clearInterval(id);
  }, [st?.busy]);

  const families = useMemo(() => {
    if (!cat) return [];
    const seen = new Map<string, Pack>();
    for (const p of cat.packs) if (!seen.has(p.family)) seen.set(p.family, p);
    return [...seen.values()];
  }, [cat]);

  if (!st) return null;
  const s = st.settings;
  const apply = async (patch: Partial<PodokonnikIconSettings>) => {
    const settings = { ...s, ...patch };
    setSt({ ...st, settings, busy: true, progress: 1 });
    try {
      await invoke(SeelenCommand.PodokonnikSetIcons, { settings });
    } catch {
      // итог — в message
    }
    refresh();
  };
  // переключатели: пак уже стоит — сразу ставим заново с новым выбором (для «Все папки» Windows спросит права);
  // пака нет — запоминаем, применится вместе с паком
  const opt = (patch: Partial<PodokonnikIconSettings>) => {
    if (s.pack && st.applied && !st.busy) {
      apply(patch);
    } else {
      setSt({ ...st, settings: { ...s, ...patch } });
    }
  };
  const name = (p: Pack) => (i18n.language.startsWith("ru") ? p.name : p.nameEn || p.name);
  const applied = cat?.packs.find((p) => p.id === st.applied);
  const appliedName = applied ? name(applied) : st.appliedName || st.applied;
  // «done:12|admin3|taskbar»: сколько поставлено, сколько общих ярлыков без прав, панель задач
  const [msg, ...flags] = st.message.startsWith("error:") ? [st.message] : st.message.split("|");
  const adminLeft = flags.find((f) => f.startsWith("admin"))?.slice(5);
  const extra = [
    adminLeft ? t("podokonnik.ico.admin_left", { n: adminLeft }) : "",
    flags.includes("taskbar") ? t("podokonnik.ico.taskbar") : "",
  ].filter(Boolean).join(" ");
  const msgText = (msg ?? "").startsWith("done:")
    ? `${t("podokonnik.ico.done", { n: msg!.slice(5) })} ${extra}`.trim()
    : msg === "restored"
    ? `${t("podokonnik.ico.restored")} ${extra}`.trim()
    : (msg ?? "").startsWith("error:")
    ? t(`podokonnik.ico.err_${msg!.slice(6)}`, {
      defaultValue: /^[A-Za-z]+\("/.test(msg!.slice(6)) ? errText(msg!.slice(6)) : t("podokonnik.ico.err"),
    })
    : "";
  const list = (cat?.packs ?? []).filter((p) => family === "all" || p.family === family);
  const favs = favorites("icons");

  /** карточка пака из каталога программы */
  const packCard = (p: Pack) => (
    <FavCell key={p.id} on={isFavorite("icons", p.id)} onToggle={() => toggleFavorite("icons", { id: p.id })}>
      <button
        className={cs.pack}
        aria-pressed={st.applied === p.id}
        disabled={st.busy}
        title={`${name(p)}\n${t("podokonnik.ico.author")}: ${p.author}\n${t("podokonnik.ico.license")}: ${p.license}`}
        onClick={() => apply({ pack: p.id })}
      >
        <span className={cs.prev} style={{ borderColor: p.color }}>
          {cat?.previews[p.id] && <img src={cat.previews[p.id]} alt="" />}
        </span>
        <b>{name(p)}</b>
        <small>
          {t("podokonnik.ico.count", { n: p.icons })}
          {p.games ? ` · ${t("podokonnik.ico.games", { n: p.games })}` : ""}
        </small>
      </button>
    </FavCell>
  );

  /** тема с gnome-look.org, отмеченная звёздочкой (каталог сайта для неё не нужен) */
  const favWebCard = (f: Fav) => (
    <FavCell key={f.id} on onToggle={() => toggleFavorite("icons", f)}>
      <button
        className={cs.pack}
        aria-pressed={st.applied === f.id}
        disabled={st.busy}
        title={f.name ?? f.id}
        onClick={() => apply({ pack: f.id })}
      >
        <span className={cs.prev} data-web="">
          {f.pics?.[0] && (
            <img src={f.pics[0]} alt="" loading="lazy" onError={(e) => (e.target as HTMLElement).remove()} />
          )}
        </span>
        <b>{f.name ?? f.id}</b>
        <small>{f.sub ?? " "}</small>
      </button>
    </FavCell>
  );

  return (
    <>
      <PkGroup>
        <PkRow
          title={t("podokonnik.ico.std")}
          desc={st.busy
            ? (s.pack
              ? t("podokonnik.ico.setting", {
                name: applied && applied.id === s.pack ? name(applied) : s.pack.startsWith("web-") ? t("podokonnik.ico.web_theme") : s.pack,
              })
              : t("podokonnik.ico.restoring"))
            : st.applied
            ? t("podokonnik.ico.now", { name: appliedName })
            : t("podokonnik.ico.now_std")}
        >
          <Button
            disabled={st.busy || !st.applied}
            onClick={async () => {
              setSt({ ...st, busy: true, progress: 1 });
              await invoke(SeelenCommand.PodokonnikIconsRestore).catch(() => {});
              refresh();
            }}
          >
            {t("podokonnik.ico.std_btn")}
          </Button>
        </PkRow>
        {st.busy && (
          <div className={cs.progress}>
            <Progress percent={st.progress} showInfo={false} strokeColor="var(--pk-accent)" />
          </div>
        )}
        {!st.busy && msgText && <PkRow title={msgText} />}
        <PkRow title={t("podokonnik.ico.explorer")} desc={t("podokonnik.ico.explorer_d")}>
          <Button onClick={() => invoke(SeelenCommand.PodokonnikRestartExplorer)}>{t("podokonnik.ico.explorer_btn")}</Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.ico.what")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.ico.apps")} desc={t("podokonnik.ico.apps_d")}>
          <PkSwitch value={s.apps} onChange={(apps) => opt({ apps })} />
        </PkRow>
        <PkRow title={t("podokonnik.ico.frame")} desc={t("podokonnik.ico.frame_d")} off={!s.apps}>
          <PkSwitch value={s.frame} onChange={(frame) => opt({ frame })} />
        </PkRow>
        <PkRow title={t("podokonnik.ico.system")} desc={t("podokonnik.ico.system_d")}>
          <PkSwitch value={s.system} onChange={(system) => opt({ system })} />
        </PkRow>
        <PkRow title={t("podokonnik.ico.folders")} desc={t("podokonnik.ico.folders_d")}>
          <PkSwitch value={s.folders} onChange={(folders) => opt({ folders })} />
        </PkRow>
        <PkRow title={t("podokonnik.ico.all")} desc={t("podokonnik.ico.all_d")}>
          <PkSwitch value={s.all} onChange={(all) => opt({ all })} />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.ico.packs")}</PkH2>
      {err && <p className={cs.note}>{t("podokonnik.ico.net")}</p>}
      {!cat && !err && <p className={cs.note}>{t("podokonnik.ico.loading")}</p>}
      {cat && (
        <div className={cs.chips}>
          <button aria-pressed={family === "fav"} onClick={() => setFamily("fav")}>
            {t("podokonnik.fav.tab")}
            {favs.length ? ` · ${favs.length}` : ""}
          </button>
          <button aria-pressed={family === "all"} onClick={() => setFamily("all")}>
            {t("podokonnik.ico.all_packs")} · {cat.packs.length}
          </button>
          {families.map((f) => (
            <button key={f.family} aria-pressed={family === f.family} onClick={() => setFamily(f.family)}>
              {name(f).split(" — ")[0]}
            </button>
          ))}
          <button aria-pressed={family === "web"} onClick={() => setFamily("web")}>
            gnome-look.org
          </button>
        </div>
      )}
      {family === "web" && <WebThemes applied={st.applied} busy={st.busy} onPick={(pack) => apply({ pack })} />}
      {family === "fav" && !favs.length && <p className={fcs.empty}>{t("podokonnik.fav.empty")}</p>}
      <div className={cs.grid} hidden={family === "web"}>
        {family === "fav"
          ? favs.map((f) => {
            const p = cat?.packs.find((x) => x.id === f.id);
            return p ? packCard(p) : f.id.startsWith("web-") ? favWebCard(f) : null;
          })
          : list.map(packCard)}
      </div>
    </>
  );
}

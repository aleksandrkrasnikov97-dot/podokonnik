// Подоконник: наборы курсоров сообщества с rw-designer.com (как в 5.x) — 11 тысяч наборов из каталога
// github.com/rohzzn/cursors. Список грузим, только когда открыли вкладку.
import { Button, Input, Select } from "antd";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import cs from "./index.module.css";
import { FavCell } from "../shared/FavCell.tsx";
import { isFavorite, toggleFavorite } from "../shared/favorites.ts";

/** [slug, название, автор, скачиваний, лицензия, ролей, анимированных, лучший, картинки: стрелка, ссылка, текст, занят] */
type Row = [string, string, string, number, number, number, number, number, number, number, number, number];
const OPEN = ["Release to Public Domain", "Attribution Required (CC by)", "Free Art (copyleft)"];

let cache: { lic: string[]; items: Row[] } | null = null;

/** быстрый поиск: курсоры как в старых Windows и Crystal Clear — о них чаще всего спрашивают */
const QUICK = ["Windows 7", "Windows XP", "Vista", "Crystal Clear"];
const norm = (s: string) => s.toLowerCase().replace(/ё/g, "е").replace(/[^\p{L}\p{N}]+/gu, " ").trim();
const img = (id: number) => (id ? `https://www.rw-designer.com/cursor-view/${id}.png` : null);

export function WebCursors({ wanted, busy, onPick }: { wanted: string; busy: string | null; onPick: (id: string, name: string) => void }) {
  const { t, i18n } = useTranslation();
  const [data, setData] = useState(cache);
  const [err, setErr] = useState(false);
  const [q, setQ] = useState("");
  const [filt, setFilt] = useState("all");
  const [sort, setSort] = useState("dl");
  const [shown, setShown] = useState(48);

  useEffect(() => {
    if (cache) return;
    fetch("./pk/cursors-web.json")
      .then((r) => r.json())
      .then((d) => {
        cache = d;
        setData(d);
      })
      .catch(() => setErr(true));
  }, []);

  const list = useMemo(() => {
    if (!data) return [];
    const words = norm(q).split(" ").filter(Boolean);
    let L = data.items.filter((r) => {
      if (filt === "full" && r[5] < 15) return false;
      if (filt === "anim" && !r[6]) return false;
      if (filt === "top" && !r[7]) return false;
      if (filt === "open" && !OPEN.includes(data.lic[r[4]] ?? "")) return false;
      if (words.length) {
        const h = norm(r[1] + " " + r[2] + " " + r[0]);
        if (!words.every((w) => h.includes(w))) return false;
      }
      return true;
    });
    if (sort === "name") L = L.slice().sort((a, b) => a[1].localeCompare(b[1]));
    else if (sort === "top") L = L.slice().sort((a, b) => b[7] - a[7] || b[3] - a[3]);
    return L;
  }, [data, q, filt, sort]);

  useEffect(() => setShown(48), [q, filt, sort]);

  const num = (n: number) => n.toLocaleString(i18n.language);

  return (
    <>
      <p className={cs.note}>{t("podokonnik.cur.web_d")}</p>
      <div className={cs.webBar}>
        <Input.Search
          allowClear
          value={q}
          placeholder={t("podokonnik.cur.web_find")}
          onChange={(e) => setQ((e.target as HTMLInputElement).value)}
        />
        <Select
          value={sort}
          onChange={setSort}
          popupMatchSelectWidth={false}
          options={[
            { value: "dl", label: t("podokonnik.cur.web_s_dl") },
            { value: "top", label: t("podokonnik.cur.web_s_top") },
            { value: "name", label: t("podokonnik.cur.web_s_name") },
          ]}
        />
      </div>
      <div className={cs.cats}>
        {["all", "full", "anim", "top", "open"].map((f) => (
          <button key={f} aria-pressed={f === filt} onClick={() => setFilt(f)}>
            {t(`podokonnik.cur.web_f_${f}`)}
          </button>
        ))}
      </div>
      {/* как в старых Windows — частые просьбы */}
      <div className={cs.cats}>
        <span className={cs.quick}>{t("podokonnik.cur.web_quick")}</span>
        {QUICK.map((w) => (
          <button key={w} aria-pressed={norm(q) === norm(w)} onClick={() => setQ(norm(q) === norm(w) ? "" : w)}>
            {w}
          </button>
        ))}
      </div>
      <p className={cs.note}>
        {err
          ? t("podokonnik.cur.web_err")
          : !data
          ? t("podokonnik.cur.web_loading")
          : list.length
          ? t("podokonnik.cur.web_count", { n: num(list.length) })
          : t("podokonnik.cur.web_none")}
      </p>
      <div className={cs.grid}>
        {list.slice(0, shown).map((r) => {
          const id = `web-${r[0]}`;
          const lic = data?.lic[r[4]] ?? "";
          const pics = [r[8], r[9], r[10]].map(img).filter((p): p is string => !!p);
          return (
            <FavCell
              key={r[0]}
              on={isFavorite("cursors", id)}
              onToggle={() => toggleFavorite("cursors", { id, name: r[1], sub: r[2], pics })}
            >
              <button
                className={cs.pack}
                aria-pressed={id === wanted}
                data-loading={busy === id ? "" : undefined}
                title={`${r[1]}\n${t("podokonnik.cur.author")}: ${r[2]}\n${t("podokonnik.cur.license")}: ${lic}\n${t("podokonnik.cur.downloads")}: ${num(r[3])}\nrw-designer.com/cursor-set/${r[0]}`}
                onClick={() => onPick(id, r[1])}
              >
                <span className={cs.pics}>
                  {[r[8], r[9], r[10]].map((p, i) => {
                    const src = img(p);
                    return src
                      ? <img key={i} className={cs.web} src={src} alt="" loading="lazy" onError={(e) => (e.target as HTMLElement).remove()} />
                      : null;
                  })}
                </span>
                <span className={cs.nm}>{r[1]}</span>
                <small>{busy === id ? t("podokonnik.cur.loading") : r[2]}</small>
              </button>
            </FavCell>
          );
        })}
      </div>
      {shown < list.length && (
        <div className={cs.more}>
          <Button onClick={() => setShown(shown + 48)}>{t("podokonnik.cur.web_more")}</Button>
        </div>
      )}
    </>
  );
}

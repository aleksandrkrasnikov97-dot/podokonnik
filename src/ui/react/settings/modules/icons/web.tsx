// Подоконник: темы значков с сайта gnome-look.org (как в 5.x) — больше тысячи тем; каталог — открытый API сайта,
// его читает программа (у сайта нет разрешения на запросы из окна).
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Button, Input, Select } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import cs from "./index.module.css";
import { FavCell } from "../shared/FavCell.tsx";
import { isFavorite, toggleFavorite } from "../shared/favorites.ts";

interface WebTheme {
  id: string;
  name: string;
  author: string;
  dl: number;
  score: number;
  pic: string;
  page: string;
  kb: number;
}

export function WebThemes({ applied, busy, onPick }: { applied: string; busy: boolean; onPick: (id: string) => void }) {
  const { t, i18n } = useTranslation();
  const [items, setItems] = useState<WebTheme[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(0);
  const [sort, setSort] = useState("dl");
  const [q, setQ] = useState("");
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState(false);

  const load = async (p: number, more: boolean) => {
    setLoading(true);
    setErr(false);
    try {
      const r: any = await invoke(SeelenCommand.PodokonnikIconsWeb, { page: p, sort, search: q });
      setItems((old) => (more ? [...old, ...(r.items ?? [])] : r.items ?? []));
      setTotal(r.total ?? 0);
      setPage(p);
    } catch {
      setErr(true);
    }
    setLoading(false);
  };
  useEffect(() => {
    load(0, false);
  }, [sort, q]);

  const num = (n: number) => n.toLocaleString(i18n.language);
  const size = (kb: number) => (kb >= 1024 ? `${(kb / 1024).toFixed(1)} МБ` : `${Math.max(1, kb)} КБ`);

  return (
    <>
      <p className={cs.note}>{t("podokonnik.ico.web_d")}</p>
      <div className={cs.webBar}>
        <Input.Search allowClear placeholder={t("podokonnik.ico.web_find")} onSearch={(v) => setQ(v.trim())} />
        <Select
          value={sort}
          onChange={setSort}
          popupMatchSelectWidth={false}
          options={[
            { value: "dl", label: t("podokonnik.ico.web_s_dl") },
            { value: "top", label: t("podokonnik.ico.web_s_top") },
            { value: "new", label: t("podokonnik.ico.web_s_new") },
          ]}
        />
      </div>
      <p className={cs.note}>
        {err
          ? t("podokonnik.ico.web_err")
          : loading && !items.length
          ? t("podokonnik.ico.loading")
          : items.length
          ? t("podokonnik.ico.web_count", { n: num(total) })
          : t("podokonnik.ico.web_none")}
      </p>
      <div className={cs.grid}>
        {items.map((w) => {
          const id = `web-${w.id}`;
          const off = w.kb < 0;
          return (
            <FavCell
              key={w.id}
              on={isFavorite("icons", id)}
              onToggle={() =>
                toggleFavorite("icons", { id, name: w.name, sub: w.author, pics: w.pic ? [w.pic] : [] })}
            >
              <button
                className={cs.pack}
                aria-pressed={applied === id}
                disabled={busy || off}
                title={`${w.name}\n${t("podokonnik.ico.author")}: ${w.author}\n${t("podokonnik.cur.downloads")}: ${num(w.dl)}\n${w.page}`}
                onClick={() => onPick(id)}
              >
                <span className={cs.prev} data-web="">
                  {w.pic && <img src={w.pic} alt="" loading="lazy" onError={(e) => (e.target as HTMLElement).remove()} />}
                </span>
                <b>{w.name}</b>
                <small>{off ? t("podokonnik.ico.web_no_archive") : `${w.author} · ${size(w.kb)}`}</small>
              </button>
            </FavCell>
          );
        })}
      </div>
      {items.length < total && !err && (
        <div className={cs.more}>
          <Button loading={loading} onClick={() => load(page + 1, true)}>{t("podokonnik.cur.web_more")}</Button>
        </div>
      )}
    </>
  );
}

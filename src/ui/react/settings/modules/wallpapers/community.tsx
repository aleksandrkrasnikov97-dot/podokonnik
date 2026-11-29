// Подоконник: «Выложить свои обои» и панель модератора (как в 5.x). Ключ модератора остаётся в программе —
// сюда приходит только «модератор или нет», запросы модератора делает программа.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Button, Checkbox, Input, message, Modal, Select } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { errText } from "../podokonnik/application.ts";
import { commItem, installAndApply, loadCommunity, mb, type WpItem } from "./application.ts";
import { wallpapers } from "../../state/resources.ts";

import cs from "./index.module.css";

const AUTHOR_KEY = "pk-comm-author";

export function useIsModerator() {
  const [mod, setMod] = useState(false);
  useEffect(() => {
    invoke(SeelenCommand.PodokonnikCommIsMod).then(setMod).catch(() => {});
  }, []);
  return mod;
}

export function ShareDialog({ open, mine, onClose }: { open: boolean; mine: WpItem[]; onClose: () => void }) {
  const { t } = useTranslation();
  const [id, setId] = useState("");
  const [title, setTitle] = useState("");
  const [author, setAuthor] = useState(() => localStorage.getItem(AUTHOR_KEY) ?? "");
  const [ok, setOk] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open || busy) return;
    const first = mine[0];
    setId(first?.id ?? "");
    setTitle(first?.title ?? "");
    setOk(false);
  }, [open]);

  const go = async () => {
    setBusy(true);
    try {
      localStorage.setItem(AUTHOR_KEY, author.trim());
    } catch {
      // ничего
    }
    try {
      await invoke(SeelenCommand.PodokonnikCommShare, { id, title: title.trim(), author: author.trim() });
      message.success(t("podokonnik.comm.shared"));
      onClose();
      loadCommunity();
    } catch (e) {
      message.error(errText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      title={t("podokonnik.comm.share_title")}
      onCancel={onClose}
      footer={[
        <Button key="c" onClick={onClose}>{busy ? t("podokonnik.comm.hide") : t("podokonnik.comm.cancel")}</Button>,
        <Button key="g" type="primary" loading={busy} disabled={!ok || !title.trim() || !id} onClick={go}>
          {t("podokonnik.comm.share_go")}
        </Button>,
      ]}
    >
      {mine.length === 0 ? <p className={cs.note}>{t("podokonnik.comm.no_mine")}</p> : (
        <div className={cs.shareForm}>
          <label>
            <span>{t("podokonnik.comm.which")}</span>
            <Select
              value={id}
              disabled={busy}
              options={mine.map((m) => ({ value: m.id, label: m.title }))}
              onChange={(v: string) => {
                setId(v);
                setTitle(mine.find((m) => m.id === v)?.title ?? "");
              }}
            />
          </label>
          <label>
            <span>{t("podokonnik.comm.name")}</span>
            <Input
              value={title}
              maxLength={80}
              disabled={busy}
              onChange={(e) => setTitle((e.target as HTMLInputElement).value)}
            />
          </label>
          <label>
            <span>{t("podokonnik.comm.author")}</span>
            <Input
              value={author}
              maxLength={40}
              disabled={busy}
              placeholder={t("podokonnik.comm.author_ph")}
              onChange={(e) => setAuthor((e.target as HTMLInputElement).value)}
            />
          </label>
          <Checkbox checked={ok} disabled={busy} onChange={(e) => setOk(e.target.checked)}>
            {t("podokonnik.comm.rules")}
          </Checkbox>
          <p className={cs.note}>{busy ? t("podokonnik.comm.uploading") : t("podokonnik.comm.limit")}</p>
        </div>
      )}
    </Modal>
  );
}

type ModFilter = "reported" | "hidden" | "all";
const WHY = ["nsfw", "violence", "copyright", "broken", "other"];

export function ModPanel() {
  const { t, i18n } = useTranslation();
  const [filter, setFilter] = useState<ModFilter>("reported");
  const [items, setItems] = useState<any[] | null>(null);
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [confirm, setConfirm] = useState("");

  const load = async (f = filter) => {
    setItems(null);
    try {
      const j: any = await invoke(SeelenCommand.PodokonnikCommMod, { path: `list?filter=${f}` });
      setItems(j.items ?? []);
      setCounts(j.counts ?? {});
    } catch (e) {
      setItems([]);
      message.error(errText(e) === "not_moderator" ? t("podokonnik.comm.bad_key") : t("podokonnik.comm.no_server"));
    }
  };
  useEffect(() => {
    load();
  }, []);

  const act = async (action: string, id: string) => {
    const safe = ["keep", "unban", "official"].includes(action);
    if (!safe && confirm !== id + action) {
      setConfirm(id + action);
      return;
    }
    setConfirm("");
    try {
      await invoke(SeelenCommand.PodokonnikCommMod, { path: `${action}/${id}` });
      message.success(t(`podokonnik.comm.done_${action}`));
      load();
      loadCommunity();
    } catch (e) {
      message.error(errText(e) === "not_moderator" ? t("podokonnik.comm.bad_key") : t("podokonnik.comm.failed"));
    }
  };

  const installed = new Set(wallpapers.value.map((w) => w.id as string));

  return (
    <div className={cs.mod}>
      <p className={cs.note}>{t("podokonnik.comm.mod_info")}</p>
      <div className={cs.chips}>
        {(["reported", "hidden", "all"] as ModFilter[]).map((f) => (
          <button
            key={f}
            aria-pressed={filter === f}
            onClick={() => {
              setFilter(f);
              load(f);
            }}
          >
            {t(`podokonnik.comm.mf_${f}`)}
            {counts[f] != null ? ` · ${counts[f]}` : ""}
          </button>
        ))}
      </div>
      {!items && <p className={cs.empty}>{t("podokonnik.wp.loading")}</p>}
      {items?.length === 0 && (
        <p className={cs.empty}>{filter === "reported" ? t("podokonnik.comm.no_reports") : t("podokonnik.wp.empty")}</p>
      )}
      {items?.map((c) => {
        const it = commItem(c);
        const have = installed.has(`@user/pk-comm-${String(c.id).replace(/[^a-zA-Z0-9]/g, "").toLowerCase()}`);
        const ask = (k: string) => confirm === c.id + k;
        const reasons = Object.entries(c.reasons ?? {}) as [string, number][];
        return (
          <div key={c.id} className={cs.modRow}>
            {c.preview ? <img src={c.preview} alt="" loading="lazy" /> : <div />}
            <div>
              <b>{c.title}</b>
              {c.official && <span className={cs.official}>{t("podokonnik.comm.official")}</span>}
              <small>
                {c.author} · {t("podokonnik.comm.author_no")}
                {c.author_id}
                {c.banned ? ` (${t("podokonnik.comm.banned")})` : ""} · {mb(c.size)} · ↓ {c.downloads} ·{" "}
                {new Date(c.created).toLocaleString(i18n.language)}
              </small>
              <small>
                {c.status === "hidden" ? t("podokonnik.comm.hidden") : t("podokonnik.comm.visible")} ·{" "}
                {t("podokonnik.comm.reports")}: {c.reports}
              </small>
              {reasons.length > 0 && (
                <div className={cs.why}>
                  {reasons.map(([k, v]) => (
                    <span key={k} data-bad={k === "nsfw" || k === "violence" ? "" : undefined}>
                      {WHY.includes(k) ? t(`podokonnik.wp.why_${k}`) : k} · {v}
                    </span>
                  ))}
                </div>
              )}
              <div className={cs.acts}>
                <Button danger onClick={() => act("delete", c.id)}>
                  {ask("delete") ? t("podokonnik.comm.sure") : t("podokonnik.comm.delete")}
                </Button>
                <Button danger onClick={() => act("ban", c.id)}>
                  {ask("ban") ? t("podokonnik.comm.sure_ban") : t("podokonnik.comm.ban")}
                </Button>
                {(c.reports > 0 || c.status === "hidden") && (
                  <Button onClick={() => act("keep", c.id)}>{t("podokonnik.comm.keep")}</Button>
                )}
                <Button onClick={() => act("official", c.id)}>
                  {c.official ? t("podokonnik.comm.unofficial") : t("podokonnik.comm.make_official")}
                </Button>
                {c.banned && <Button onClick={() => act("unban", c.id)}>{t("podokonnik.comm.unban")}</Button>}
                <Button onClick={() => installAndApply(it)}>
                  {have ? t("podokonnik.comm.apply") : t("podokonnik.comm.look")}
                </Button>
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
}

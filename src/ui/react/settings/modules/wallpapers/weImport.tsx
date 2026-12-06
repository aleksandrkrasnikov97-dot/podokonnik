// Подоконник 6.0.9: перенос обоев из Wallpaper Engine — подписки из Мастерской Steam и свои проекты.
// Видео, сцены и веб-обои; программы (application) не поддерживаются. Файлы на том же диске не копируются,
// а связываются (жёсткие ссылки) — место второй раз не занимают.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Button, message, Modal, Spin } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import cs from "./weImport.module.css";

interface WeItem {
  id: string;
  title: string;
  kind: "video" | "scene" | "web";
  preview: string | null;
  imported: boolean;
}

export function WeImportDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const [items, setItems] = useState<WeItem[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setItems(null);
    setPicked(new Set());
    invoke(SeelenCommand.PodokonnikWeList)
      .then((v) => setItems(Array.isArray(v) ? (v as unknown as WeItem[]) : []))
      .catch(() => setItems([]));
  }, [open]);

  const fresh = (items ?? []).filter((i) => !i.imported);
  const allPicked = fresh.length > 0 && fresh.every((i) => picked.has(i.id));

  const toggle = (id: string) => {
    const next = new Set(picked);
    next.has(id) ? next.delete(id) : next.add(id);
    setPicked(next);
  };

  const run = async () => {
    setBusy(true);
    try {
      const n = await invoke(SeelenCommand.PodokonnikWeImport, { ids: [...picked] });
      message.success(t("podokonnik.we.done", { n }));
      onClose();
    } catch {
      message.error(t("podokonnik.we.error"));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      onCancel={onClose}
      centered
      width={860}
      title={t("podokonnik.we.title")}
      footer={
        <div className={cs.footer}>
          <Button
            disabled={!fresh.length}
            onClick={() => setPicked(allPicked ? new Set() : new Set(fresh.map((i) => i.id)))}
          >
            {allPicked ? t("podokonnik.we.none") : t("podokonnik.we.all")}
          </Button>
          <Button type="primary" loading={busy} disabled={!picked.size} onClick={run}>
            {t("podokonnik.we.import", { n: picked.size })}
          </Button>
        </div>
      }
    >
      <p className={cs.lead}>{t("podokonnik.we.lead")}</p>
      {items === null && (
        <div className={cs.empty}>
          <Spin />
        </div>
      )}
      {items?.length === 0 && <div className={cs.empty}>{t("podokonnik.we.empty")}</div>}
      {!!items?.length && (
        <div className={cs.grid}>
          {items.map((it) => (
            <button
              key={it.id}
              className={cs.card}
              disabled={it.imported}
              aria-pressed={picked.has(it.id)}
              onClick={() => toggle(it.id)}
            >
              <div className={cs.thumb}>
                {it.preview && <img src={convertFileSrc(it.preview)} alt="" loading="lazy" />}
                <span className={cs.kind}>{t(`podokonnik.we.k_${it.kind}`)}</span>
                {it.imported && <span className={cs.done}>{t("podokonnik.we.already")}</span>}
              </div>
              <span className={cs.name}>{it.title}</span>
            </button>
          ))}
        </div>
      )}
    </Modal>
  );
}

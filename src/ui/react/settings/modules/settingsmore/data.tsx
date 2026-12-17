// Подоконник 6.1.4: просили в группе — «откатиться на прошлую версию прямо из программы» (когда в новой что-то
// сломалось) и «сохранить все настройки, чтобы не настраивать заново после переустановки Windows».
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { Button, message, Modal, Spin } from "antd";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { PkRow } from "../../components/pk/index.tsx";
import cs from "./data.module.css";
import { newer, shortNotes } from "./versions.ts";

/** с этой версии Подоконник после отката сам не предлагает новую */
const HOLD_SINCE = "6.1.4";

export interface Release {
  version: string;
  date: string;
  notes: string;
  url: string;
  size: number;
  current: boolean;
}

interface Releases {
  /** версия, что стоит сейчас (может быть новее всех выпусков — тестовая) */
  current: string;
  releases: Release[];
}

export function VersionsRow() {
  const { t } = useTranslation();
  const [show, setShow] = useState(false);
  const [list, setList] = useState<Release[] | null>(null);
  const [current, setCurrent] = useState("");
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    setShow(true);
    setError(null);
    setList(null);
    try {
      const res = (await invoke(SeelenCommand.PodokonnikReleases)) as unknown as Releases;
      setCurrent(res.current);
      setList(res.releases);
    } catch (e) {
      setError(String(e).includes("store") ? t("podokonnik.app.versions_store") : t("podokonnik.app.versions_error"));
    }
  };

  const install = (r: Release) => {
    // до 6.1.4 версии не знали про откат и сами предлагают обновиться; с 6.1.4 — молчат, пока не нажмёшь «Проверить»
    const asksToUpdate = newer(current, r.version) && newer(HOLD_SINCE, r.version);
    Modal.confirm({
      title: t("podokonnik.app.versions_q", { v: r.version }),
      content: (
        <>
          <p style={{ margin: 0 }}>{t("podokonnik.app.versions_q_d", { v: r.version })}</p>
          {asksToUpdate && <p style={{ margin: "8px 0 0" }}>{t("podokonnik.app.versions_q_old")}</p>}
        </>
      ),
      okText: t("podokonnik.app.versions_install"),
      cancelText: t("podokonnik.app.cancel"),
      centered: true,
      onOk: async () => {
        try {
          await invoke(SeelenCommand.PodokonnikInstallVersion, { version: r.version, url: r.url, size: r.size });
        } catch (e) {
          message.error(t("podokonnik.app.backup_error", { e: String(e) }));
        }
      },
    });
  };

  return (
    <>
      <PkRow title={t("podokonnik.app.versions")} desc={t("podokonnik.app.versions_d")}>
        <Button onClick={load}>{t("podokonnik.app.versions_btn")}</Button>
      </PkRow>
      <Modal
        open={show}
        title={t("podokonnik.app.versions_title")}
        footer={null}
        centered
        onCancel={() => setShow(false)}
        width={520}
      >
        {error && <p className={cs.msg}>{error}</p>}
        {!error && !list && (
          <div className={cs.msg}>
            <Spin size="small" /> {t("podokonnik.app.versions_loading")}
          </div>
        )}
        {list && current && <p className={cs.msg}>{t("podokonnik.app.versions_cur", { v: current })}</p>}
        {list && (
          <div className={cs.list}>
            {list.map((r) => (
              <div className={cs.item} key={r.version}>
                <div className={cs.text}>
                  <b>{r.version}</b>
                  <span className={cs.date}>{r.date.split("-").reverse().join(".")}</span>
                  {shortNotes(r.notes) && <div className={cs.notes}>{shortNotes(r.notes)}</div>}
                </div>
                {r.current
                  ? <span className={cs.now}>{t("podokonnik.app.versions_now")}</span>
                  : <Button size="small" onClick={() => install(r)}>{t("podokonnik.app.versions_install")}</Button>}
              </div>
            ))}
          </div>
        )}
      </Modal>
    </>
  );
}

export function BackupRow() {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);

  const fail = (e: unknown) => {
    const s = String(e);
    message.error(
      s.includes("not_backup") ? t("podokonnik.app.backup_not") : t("podokonnik.app.backup_error", { e: s }),
    );
  };

  const exportCopy = async () => {
    const day = new Date().toISOString().slice(0, 10);
    const path = await saveDialog({
      defaultPath: `${t("podokonnik.app.backup_file")} ${day}.zip`,
      filters: [{ name: "Zip", extensions: ["zip"] }],
    }).catch(() => null);
    if (!path) return;
    setBusy(true);
    try {
      await invoke(SeelenCommand.PodokonnikBackupExport, { path });
      message.success(t("podokonnik.app.backup_saved"));
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const importCopy = async () => {
    const path = await openDialog({ multiple: false, filters: [{ name: "Zip", extensions: ["zip"] }] }).catch(() =>
      null
    );
    if (!path || Array.isArray(path)) return;
    Modal.confirm({
      title: t("podokonnik.app.backup_q"),
      content: t("podokonnik.app.backup_q_d"),
      okText: t("podokonnik.app.backup_load"),
      cancelText: t("podokonnik.app.cancel"),
      centered: true,
      onOk: async () => {
        try {
          await invoke(SeelenCommand.PodokonnikBackupImport, { path });
        } catch (e) {
          fail(e);
        }
      },
    });
  };

  return (
    <PkRow title={t("podokonnik.app.backup")} desc={t("podokonnik.app.backup_d")}>
      <div className={cs.buttons}>
        <Button loading={busy} onClick={exportCopy}>{t("podokonnik.app.backup_save")}</Button>
        <Button onClick={importCopy}>{t("podokonnik.app.backup_load")}</Button>
      </div>
    </PkRow>
  );
}

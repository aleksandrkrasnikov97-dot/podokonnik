// Подоконник: «Главная» — большой баннер во всю ширину и три под ним.
// Картинки и ссылки меняет модератор; ключ модератора остаётся в программе — сюда приходит только «модератор или нет».
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, Input, message, Modal, Popconfirm } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { errText } from "../podokonnik/application.ts";
import cs from "./index.module.css";

export interface Banner {
  slot: number;
  title: string;
  link: string;
  image: string;
  icon?: string;
  custom?: boolean;
}

interface BannersState {
  banners: Banner[];
  mod: boolean;
}

const CACHE_KEY = "pk-banners";

function cached(): BannersState | null {
  try {
    const v = JSON.parse(localStorage.getItem(CACHE_KEY) || "null");
    return v && Array.isArray(v.banners) ? v : null;
  } catch {
    return null;
  }
}

export function BannersPage() {
  const [state, setState] = useState<BannersState | null>(cached);
  const [edit, setEdit] = useState<Banner | null>(null);

  const apply = (v: BannersState) => {
    setState(v);
    try {
      localStorage.setItem(CACHE_KEY, JSON.stringify({ banners: v.banners, mod: false }));
    } catch {
      // ничего
    }
  };

  useEffect(() => {
    invoke(SeelenCommand.PodokonnikBanners).then((v) => apply(v as unknown as BannersState)).catch(() => {});
  }, []);

  const list = state?.banners ?? [];
  const big = list.find((b) => b.slot === 0);
  const small = [1, 2, 3].map((s) => list.find((b) => b.slot === s));
  const mod = !!state?.mod;

  return (
    <div className={cs.page}>
      {big ? <BannerCard b={big} big mod={mod} onEdit={setEdit} /> : <div className={`${cs.card} ${cs.big} ${cs.skeleton}`} />}
      <div className={cs.row}>
        {small.map((b, i) => b ? <BannerCard key={b.slot} b={b} mod={mod} onEdit={setEdit} /> : <div key={i} className={`${cs.card} ${cs.skeleton}`} />)}
      </div>
      {edit && <EditBanner b={edit} onClose={() => setEdit(null)} onSaved={(v) => apply(v)} />}
    </div>
  );
}

function BannerCard({ b, big, mod, onEdit }: { b: Banner; big?: boolean; mod: boolean; onEdit: (b: Banner) => void }) {
  const [broken, setBroken] = useState(false);
  const img = b.image && !broken ? b.image : "";
  const cls = `${cs.card} ${big ? cs.big : ""} ${img ? "" : cs.plain} ${cs[`tone${b.slot}`] ?? ""}`;
  const body = (
    <>
      {img ? <img src={img} alt="" draggable={false} loading={big ? "eager" : "lazy"} onError={() => setBroken(true)} /> : (
        <div className={cs.art}>
          <Icon iconName={(b.icon || "TbSparkles") as any} size={big ? 150 : 76} />
        </div>
      )}
      <div className={cs.shade} />
      {b.title && (
        <div className={cs.caption}>
          <span className={cs.title}>{b.title}</span>
          {b.link && (
            <span className={cs.go}>
              <Icon iconName="TbArrowUpRight" />
            </span>
          )}
        </div>
      )}
    </>
  );
  return (
    <div className={cs.wrap}>
      {b.link
        ? <a className={cls} href={b.link} target="_blank" rel="noreferrer">{body}</a>
        : <div className={cls}>{body}</div>}
      {mod && (
        <button className={cs.edit} onClick={() => onEdit(b)} aria-label="edit">
          <Icon iconName="TbPencil" />
        </button>
      )}
    </div>
  );
}

function EditBanner({ b, onClose, onSaved }: { b: Banner; onClose: () => void; onSaved: (v: BannersState) => void }) {
  const { t } = useTranslation();
  const [title, setTitle] = useState(b.title);
  const [link, setLink] = useState(b.link);
  const [image, setImage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const pick = async () => {
    const file = await openDialog({
      multiple: false,
      title: t("podokonnik.ban.pick"),
      filters: [{ name: "image", extensions: ["jpg", "jpeg", "png", "webp", "bmp", "gif"] }],
    });
    if (typeof file === "string") setImage(file);
  };

  const send = async (clear: boolean) => {
    setBusy(true);
    try {
      const v = await invoke(SeelenCommand.PodokonnikBannerSet, { slot: b.slot, title, link, image, clear });
      onSaved(v as unknown as BannersState);
      message.success(clear ? t("podokonnik.ban.cleared") : t("podokonnik.ban.saved"));
      onClose();
    } catch (e) {
      message.error(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const linkOk = !link.trim() || /^(https?:\/\/|tg:\/\/)/i.test(link.trim());

  return (
    <Modal
      open
      title={b.slot === 0 ? t("podokonnik.ban.edit_big") : t("podokonnik.ban.edit_small", { n: b.slot })}
      onCancel={onClose}
      footer={[
        b.custom
          ? (
            <Popconfirm key="x" title={t("podokonnik.ban.clear_q")} onConfirm={() => send(true)}>
              <Button danger disabled={busy} style={{ float: "left" }}>{t("podokonnik.ban.clear")}</Button>
            </Popconfirm>
          )
          : null,
        <Button key="c" onClick={onClose} disabled={busy}>{t("podokonnik.comm.cancel")}</Button>,
        <Button key="s" type="primary" loading={busy} disabled={!linkOk} onClick={() => send(false)}>
          {t("podokonnik.ban.save")}
        </Button>,
      ]}
    >
      <div className={cs.form}>
        <label>
          <span>{t("podokonnik.ban.title")}</span>
          <Input value={title} maxLength={80} onChange={(e) => setTitle((e.target as HTMLInputElement).value)} disabled={busy} />
        </label>
        <label>
          <span>{t("podokonnik.ban.link")}</span>
          <Input
            value={link}
            placeholder="https://"
            status={linkOk ? undefined : "error"}
            onChange={(e) => setLink((e.target as HTMLInputElement).value)}
            disabled={busy}
          />
        </label>
        <label>
          <span>{t("podokonnik.ban.image")}</span>
          <div className={cs.pickRow}>
            <Button onClick={pick} disabled={busy}>
              <Icon iconName="TbPhoto" /> {t("podokonnik.ban.pick")}
            </Button>
            <span className={cs.file}>{image ? image.split(/[\\/]/).pop() : t("podokonnik.ban.keep")}</span>
          </div>
          <small>{b.slot === 0 ? t("podokonnik.ban.size_big") : t("podokonnik.ban.size_small")}</small>
        </label>
      </div>
    </Modal>
  );
}

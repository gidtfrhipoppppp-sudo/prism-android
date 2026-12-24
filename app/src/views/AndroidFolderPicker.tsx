import { useEffect, useState } from "react";
import { Modal } from "../components/Modal";
import { Icon } from "../design/icons";
import { t } from "../lib/i18n";
import { useApp } from "../lib/store";
import { resolveFolderPicker, useFolderPicker } from "../lib/win";

/** Folder chooser for Android (the dialog plugin has no directory picker there). The user can
 *  type a path or jump to one of the shared/app/download folders Prism knows about. */
export function AndroidFolderPicker() {
  const request = useFolderPicker((s) => s.request);
  const storage = useApp((s) => s.storageStatus);
  const dataDir = useApp((s) => s.dataDir);
  const [path, setPath] = useState("");

  useEffect(() => {
    if (request) setPath(request.defaultPath || storage?.defaultDownload || storage?.appDownload || "");
  }, [request, storage?.defaultDownload, storage?.appDownload]);

  if (!request) return null;
  const renderPath = (p?: string | null) => (p ? p.replace(/\\/g, "/") : "");
  const edited = path.trim();
  const confirm = () => {
    if (edited) resolveFolderPicker(edited);
  };
  const choices: { label: string; path: string; icon: "folder" | "download" | "folder-open" }[] = [
    ...(storage?.publicDownload
      ? [{ label: t("Shared Download folder"), path: renderPath(storage.publicDownload), icon: "download" as const }]
      : []),
    ...(storage?.appDownload
      ? [{ label: t("App Download folder"), path: renderPath(storage.appDownload), icon: "folder" as const }]
      : []),
    ...(dataDir
      ? [{ label: t("Prism data folder"), path: renderPath(`${dataDir}/Downloads`), icon: "folder-open" as const }]
      : []),
  ];

  return (
    <Modal
      open
      onClose={() => resolveFolderPicker(null)}
      width={520}
      title={t("Choose folder")}
      icon={<Icon name="folder-open" size={18} className="text-accent" />}
      footer={
        <>
          <button type="button" className="btn btn--ghost" onClick={() => resolveFolderPicker(null)}>
            {t("Cancel")}
          </button>
          <span className="spacer" />
          <button type="button" className="btn btn--primary" onClick={confirm} disabled={!edited}>
            {t("Use this folder")}
          </button>
        </>
      }
    >
      <div className="srow">
        <div className="srow__txt">
          <div className="srow__t1">{t("Folder path")}</div>
          <div className="srow__t2">{t("Type a full folder path, or pick a known folder below.")}</div>
        </div>
      </div>
      <label className="input">
        <input
          value={path}
          onChange={(e) => setPath(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") confirm();
          }}
          placeholder="/storage/emulated/0/Download/Prism"
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          data-autofocus
        />
      </label>
      <div className="group">
        {choices.map((c) => (
          <button
            key={c.path}
            type="button"
            className={`srow${edited.replace(/\\/g, "/") === c.path ? " on" : ""}`}
            onClick={() => setPath(c.path)}
            style={{ width: "100%", textAlign: "left", background: "none", border: 0, cursor: "pointer" }}
          >
            <Icon name={c.icon} size={18} />
            <span className="srow__txt">
              <span className="srow__t1">{c.label}</span>
              <span className="srow__t2 t-mono">{c.path}</span>
            </span>
          </button>
        ))}
      </div>
      {storage && !storage.allFiles && (
        <p className="hint">
          {t("Without All files access, other folders may not be writable. Grant it in Settings › Downloads.")}
        </p>
      )}
    </Modal>
  );
}

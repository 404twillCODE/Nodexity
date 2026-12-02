import { useCallback, useEffect, useState } from "react";

/** Update and patch note calls. Only the Rust app provides them. */
export interface PatchNote {
  version: string;
  items: string[];
}
export interface UpdatesApi {
  info: () => Promise<{ version: string; notes: PatchNote[]; unseen: PatchNote[] }>;
  check: () => Promise<{ success: boolean; version?: string | null; canInstall?: boolean; error?: string }>;
  install: () => Promise<{ success: boolean; error?: string }>;
  openDownloadPage: () => Promise<void>;
}

export const updatesApi = (): UpdatesApi | undefined =>
  (window.electronAPI as { updates?: UpdatesApi } | undefined)?.updates;

export function NotesDialog({ title, notes, onClose }: { title: string; notes: PatchNote[]; onClose: () => void }) {
  return (
    <div className="nodexity-app app-confirm-dialog fixed inset-0 z-[9998] flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
      <div className="system-card w-full max-w-lg p-6 max-h-[80vh] flex flex-col" role="dialog" aria-label={title}>
        <div className="text-lg font-semibold text-text-primary font-mono mb-3">{title}</div>
        <div className="overflow-y-auto pr-2">
          {notes.map((note) => (
            <div key={note.version} className="mb-4">
              <div className="text-sm font-semibold text-text-primary font-mono mb-1">Version {note.version}</div>
              <ul className="list-disc pl-5 text-sm text-text-secondary font-mono space-y-1">
                {note.items.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </div>
          ))}
        </div>
        <div className="flex justify-end mt-3">
          <button className="btn-primary" onClick={onClose}>CLOSE</button>
        </div>
      </div>
    </div>
  );
}

function UpdateDialog({ version, canInstall, onClose }: { version: string; canInstall: boolean; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const update = async () => {
    const api = updatesApi();
    if (!api) return;
    if (!canInstall) {
      await api.openDownloadPage();
      onClose();
      return;
    }
    setBusy(true);
    setError("");
    const result = await api.install().catch((e) => ({ success: false, error: String(e) }));
    // On success the app restarts, so only a failure comes back to the screen.
    if (!result.success) {
      setError(result.error || "The update failed");
      setBusy(false);
    }
  };

  return (
    <div className="nodexity-app app-confirm-dialog fixed inset-0 z-[9998] flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
      <div className="system-card w-full max-w-md p-6" role="dialog" aria-label="Update available">
        <div className="text-lg font-semibold text-text-primary font-mono mb-3">Update available</div>
        <div className="text-sm text-text-secondary font-mono mb-2">Nodexity {version} is ready.</div>
        <div className="text-xs text-text-muted font-mono mb-4">
          {canInstall ? "Nodexity will restart. Running servers will stop." : "Download it from the releases page."}
        </div>
        {error && <div className="text-xs text-red-400 font-mono mb-4">{error}</div>}
        <div className="flex justify-end gap-3">
          <button className="btn-secondary" onClick={onClose} disabled={busy}>LATER</button>
          {error && <button className="btn-secondary" onClick={() => void updatesApi()?.openDownloadPage()}>DOWNLOAD PAGE</button>}
          <button className="btn-primary" onClick={() => void update()} disabled={busy}>
            {busy ? "UPDATING…" : canInstall ? "UPDATE NOW" : "OPEN PAGE"}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Shows "What's new" once after an update, and offers a newer release. */
export default function UpdateCenter() {
  const [unseen, setUnseen] = useState<PatchNote[]>([]);
  const [update, setUpdate] = useState<{ version: string; canInstall: boolean } | null>(null);

  const check = useCallback(async () => {
    const api = updatesApi();
    const settings = await window.electronAPI?.server.getAppSettings();
    if (!api || settings?.autoUpdateCheck === false) return;
    const found = await api.check();
    if (found.success && found.version) setUpdate({ version: found.version, canInstall: !!found.canInstall });
  }, []);

  useEffect(() => {
    const api = updatesApi();
    if (!api) return;
    void api.info().then((info) => {
      if (info.unseen.length) setUnseen(info.unseen);
    });
    const first = window.setTimeout(() => void check().catch(() => {}), 5000);
    const daily = window.setInterval(() => void check().catch(() => {}), 24 * 60 * 60 * 1000);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(daily);
    };
  }, [check]);

  if (unseen.length) return <NotesDialog title="What's new" notes={unseen} onClose={() => setUnseen([])} />;
  if (update) return <UpdateDialog {...update} onClose={() => setUpdate(null)} />;
  return null;
}

/** Version, patch notes and update check for the About tab. */
export function AboutUpdates() {
  const [notes, setNotes] = useState<PatchNote[]>([]);
  const [open, setOpen] = useState(false);
  const [status, setStatus] = useState("");
  const [update, setUpdate] = useState<{ version: string; canInstall: boolean } | null>(null);

  useEffect(() => {
    void updatesApi()?.info().then((info) => setNotes(info.notes));
  }, []);

  if (!updatesApi()) return null;

  const check = async () => {
    setStatus("Checking…");
    const found = await updatesApi()!.check().catch((e) => ({ success: false, error: String(e) }) as const);
    if (!found.success) setStatus("Could not check for updates.");
    else if ("version" in found && found.version) {
      setStatus("");
      setUpdate({ version: found.version, canInstall: !!found.canInstall });
    } else setStatus("You have the newest version.");
  };

  return (
    <div className="mb-6">
      <div className="flex items-center gap-3">
        <button className="btn-secondary" onClick={() => setOpen(true)}>PATCH NOTES</button>
        <button className="btn-secondary" onClick={() => void check()}>CHECK FOR UPDATES</button>
        <span className="text-xs text-text-muted font-mono">{status}</span>
      </div>
      {open && <NotesDialog title="Patch notes" notes={notes} onClose={() => setOpen(false)} />}
      {update && <UpdateDialog {...update} onClose={() => setUpdate(null)} />}
    </div>
  );
}

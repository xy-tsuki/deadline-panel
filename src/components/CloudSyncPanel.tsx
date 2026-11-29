import { useToolDisclosure } from "../ToolDisclosure";
import { useEffect, useState } from "react";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import {
  generateSyncCode,
  hasDefaultSupabaseConfig,
  loadSupabaseSyncSettings,
  saveSupabaseSyncSettings
} from "../sync/supabaseSync";
import { Cloud, Copy, KeyRound, RefreshCw } from "lucide-react";

export function CloudSyncPanel() {
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);
  const syncWithCloud = useDeadlineStore((state) => state.syncWithCloud);
  const [isOpen, setIsOpen] = useToolDisclosure("cloud");
  const [syncUrl, setSyncUrl] = useState("");
  const [syncAnonKey, setSyncAnonKey] = useState("");
  const [syncCode, setSyncCode] = useState("");
  const [isSyncPending, setIsSyncPending] = useState(false);
  const [showSyncAdvanced, setShowSyncAdvanced] = useState(() => !hasDefaultSupabaseConfig());
  const [isConfirmingSyncCode, setIsConfirmingSyncCode] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!isOpen) return;

    let isMounted = true;
    void loadSupabaseSyncSettings()
      .then((settings) => {
        if (!isMounted) return;
        setSyncUrl(settings.url);
        setSyncAnonKey(settings.anonKey);
        setSyncCode(settings.syncCode);
      })
      .catch(() => {
        if (isMounted) setSyncCode("");
      });

    return () => {
      isMounted = false;
    };
  }, [isOpen]);

  useEffect(() => {
    if (!message) return;

    const timer = window.setTimeout(() => setMessage(null), 3200);
    return () => window.clearTimeout(timer);
  }, [message]);

  useEffect(() => {
    if (!isConfirmingSyncCode) return;

    const timer = window.setTimeout(() => setIsConfirmingSyncCode(false), 6000);
    return () => window.clearTimeout(timer);
  }, [isConfirmingSyncCode]);

  async function handleSaveSyncConfig() {
    setIsSyncPending(true);
    setMessage(null);
    try {
      const code = syncCode.trim() || generateSyncCode();
      setSyncCode(code);
      await saveSupabaseSyncSettings({ url: syncUrl, anonKey: syncAnonKey, syncCode: code });
      setMessage(ui.settings.syncConfigSaved);
    } catch {
      setMessage(ui.settings.syncConfigFailed);
    } finally {
      setIsSyncPending(false);
    }
  }

  function handleGenerateSyncCode() {
    if (!isConfirmingSyncCode) {
      setIsConfirmingSyncCode(true);
      setMessage(ui.settings.confirmGenerateSyncCode);
      return;
    }

    setSyncCode(generateSyncCode());
    setIsConfirmingSyncCode(false);
    setMessage(ui.settings.syncCodeGenerated);
  }

  async function handleCopySyncCode() {
    try {
      const code = syncCode.trim();
      if (!code) return;
      await navigator.clipboard.writeText(code);
      setMessage(ui.settings.syncCodeCopied);
    } catch {
      setMessage(ui.settings.syncCodeCopyFailed);
    }
  }

  async function handleSyncNow() {
    setIsSyncPending(true);
    setMessage(ui.settings.syncingNow);
    try {
      const code = syncCode.trim() || generateSyncCode();
      setSyncCode(code);
      await saveSupabaseSyncSettings({ url: syncUrl, anonKey: syncAnonKey, syncCode: code });
      await syncWithCloud();
      setMessage(ui.settings.syncDone);
    } catch {
      setMessage(ui.settings.syncFailed);
    } finally {
      setIsSyncPending(false);
    }
  }

  return (
    <section className="panel-section panel-section--sync">
      <button type="button" className="add-toggle" onClick={() => setIsOpen((value) => !value)}>
        <Cloud aria-hidden="true" />
        <span>{ui.settings.cloudSync}</span>
      </button>

      {isOpen ? (
        <div className="settings-panel">
          <div className="settings-row settings-row--stack">
            <div>
              <p className="setting-title">{ui.settings.cloudSync}</p>
              <p className="setting-copy">{ui.settings.cloudSyncCopy}</p>
            </div>
            <div className="sync-form">
              <div className="sync-code-row">
                <input
                  className="settings-input"
                  value={syncCode}
                  placeholder={ui.settings.syncCode}
                  onChange={(event) => setSyncCode(event.target.value)}
                />
                <button type="button" className="icon-button" title={ui.settings.copySyncCode} disabled={!syncCode.trim()} onClick={() => void handleCopySyncCode()}>
                  <Copy aria-hidden="true" />
                </button>
              </div>
              {showSyncAdvanced ? (
                <>
                  <input
                    className="settings-input"
                    value={syncUrl}
                    placeholder={ui.settings.supabaseUrl}
                    onChange={(event) => setSyncUrl(event.target.value)}
                  />
                  <input
                    className="settings-input"
                    type="password"
                    value={syncAnonKey}
                    placeholder={ui.settings.supabaseAnonKey}
                    onChange={(event) => setSyncAnonKey(event.target.value)}
                  />
                </>
              ) : null}
              <div className="settings-actions">
                <button type="button" className="text-button" disabled={isSyncPending} onClick={() => void handleSaveSyncConfig()}>
                  <Cloud aria-hidden="true" />
                  {ui.settings.saveSyncConfig}
                </button>
                <button type="button" className="text-button" disabled={isSyncPending} onClick={handleGenerateSyncCode}>
                  <RefreshCw aria-hidden="true" />
                  {isConfirmingSyncCode ? ui.settings.confirmGenerateSyncCodeButton : ui.settings.generateSyncCode}
                </button>
                <button type="button" className="text-button" onClick={() => setShowSyncAdvanced((value) => !value)}>
                  <KeyRound aria-hidden="true" />
                  {showSyncAdvanced ? ui.settings.hideSyncAdvanced : ui.settings.showSyncAdvanced}
                </button>
                <button type="button" className="text-button" disabled={isSyncPending} onClick={() => void handleSyncNow()}>
                  <RefreshCw aria-hidden="true" />
                  {ui.settings.syncNow}
                </button>
              </div>
              {message ? <p className="setting-message">{message}</p> : null}
            </div>
          </div>
        </div>
      ) : null}
    </section>
  );
}

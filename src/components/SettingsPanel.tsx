import { NotificationSettings } from "../NotificationSettings";
import { LiquidTextSegments } from "../LiquidTextSegments";
import { JsonFileControls } from "../JsonFileControls";
import { TopNSegments } from "../TopNSegments";
import { AppearanceSettings } from "../AppearanceSettings";
import { useEffect, useRef, useState } from "react";
import { check, type DownloadEvent } from "@tauri-apps/plugin-updater";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings, languageName, languageOptions, resolveLanguage } from "../i18n";
import { APP_VERSION } from "../version";
import {
  getAutostartEnabled,
  backupDatabase,
  hidePanelForMinutes,
  isTauriRuntime,
  openDataDir,
  openSettingsWindow,
  resetPanelPosition,
  setAutostartEnabled,
  restartApp,
  showPanel
} from "../runtime/tauri";
import { Database, EyeOff, FolderOpen, RefreshCw, RotateCcw, Settings, Star } from "lucide-react";
import { normalizeVersion, compareVersions } from "../domain/versionCompare";
import {
  updaterStatusText,
  RELEASES_API_URL,
  UPDATE_DOWNLOAD_TIMEOUT_MS,
  type LatestReleaseResponse,
  formatTemplate
} from "../updater";

export function SettingsPanel({ standalone = false }: { standalone?: boolean }) {
  const language = useDeadlineStore((state) => state.language);
  const setLanguage = useDeadlineStore((state) => state.setLanguage);
  const ui = getStrings(language);
  const focusLimit = useDeadlineStore((state) => state.focusLimit);
  const setFocusLimit = useDeadlineStore((state) => state.setFocusLimit);
  const [isAvailable] = useState(() => isTauriRuntime());
  const isOpen = standalone;
  const [isOpeningSettings, setIsOpeningSettings] = useState(false);
  const openingSettings = useRef(false);
  const [isAutostartEnabled, setIsAutostartEnabled] = useState(false);
  const [isAutostartPending, setIsAutostartPending] = useState(false);
  const [isUpdatePending, setIsUpdatePending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!isAvailable || !isOpen) return;

    let isMounted = true;
    void getAutostartEnabled()
      .then((enabled) => {
        if (isMounted) setIsAutostartEnabled(enabled);
      })
      .catch(() => {
        if (isMounted) setMessage(ui.settings.autostartReadFailed);
      });

    return () => {
      isMounted = false;
    };
  }, [isAvailable, isOpen, ui.settings.autostartReadFailed]);

  useEffect(() => {
    if (!message) return;

    const timer = window.setTimeout(() => setMessage(null), 3200);
    return () => window.clearTimeout(timer);
  }, [message]);

  if (!isAvailable && !standalone) {
    return null;
  }

  async function handleAutostartToggle(nextEnabled: boolean) {
    setIsAutostartPending(true);
    setMessage(null);
    try {
      const confirmed = await setAutostartEnabled(nextEnabled);
      setIsAutostartEnabled(confirmed);
      setMessage(confirmed ? ui.settings.autostartOn : ui.settings.autostartOff);
    } catch {
      setMessage(ui.settings.autostartFailed);
    } finally {
      setIsAutostartPending(false);
    }
  }

  async function handleBackup() {
    try {
      const backupPath = await backupDatabase();
      setMessage(backupPath ? `${ui.settings.backupTo} ${backupPath}` : ui.settings.backupDone);
    } catch {
      setMessage(ui.settings.backupFailed);
    }
  }

  async function handleOpenDataDir() {
    try {
      await openDataDir();
    } catch {
      setMessage(ui.settings.dataDirFailed);
    }
  }

  async function handleResetPosition() {
    try {
      await resetPanelPosition();
      setMessage(ui.settings.resetDone);
    } catch {
      setMessage(ui.settings.resetFailed);
    }
  }

  async function handleHideFor(minutes: number) {
    try {
      await hidePanelForMinutes(minutes);
    } catch {
      setMessage(ui.settings.hideFailed);
    }
  }

  async function handleOpenSettings() {
    if (standalone || openingSettings.current) return;
    openingSettings.current = true; setIsOpeningSettings(true);
    try { await openSettingsWindow(ui.settings.title); }
    catch (error) { setMessage(String(error)); }
    finally { openingSettings.current = false; setIsOpeningSettings(false); }
  }

  async function handleCheckUpdates() {
    setIsUpdatePending(true);
    setMessage(ui.settings.checkingUpdates);
    try {
      if (isTauriRuntime()) {
        const updaterText = updaterStatusText[resolveLanguage(language)];
        const update = await check();
        if (!update) {
          setMessage(formatTemplate(ui.settings.upToDate, { version: APP_VERSION }));
          return;
        }

        let downloadedBytes = 0;
        let totalBytes = 0;
        const version = normalizeVersion(update.version);
        const confirmed = window.confirm(formatTemplate(updaterText.confirmInstall, { version }));
        if (!confirmed) {
          setMessage(updaterText.cancelled);
          return;
        }

        setMessage(formatTemplate(updaterText.available, { version }));
        await update.downloadAndInstall((event: DownloadEvent) => {
          if (event.event === "Started") {
            downloadedBytes = 0;
            totalBytes = event.data.contentLength ?? 0;
            setMessage(updaterText.downloading);
            return;
          }
          if (event.event === "Progress") {
            downloadedBytes += event.data.chunkLength;
            if (totalBytes > 0) {
              const progress = Math.min(99, Math.round((downloadedBytes / totalBytes) * 100));
              setMessage(formatTemplate(updaterText.downloadingProgress, { progress: String(progress) }));
            } else {
              setMessage(updaterText.downloading);
            }
            return;
          }
          setMessage(updaterText.installing);
        }, { timeout: UPDATE_DOWNLOAD_TIMEOUT_MS });

        setMessage(updaterText.restarting);
        await restartApp();
        return;
      }

      const response = await fetch(RELEASES_API_URL, {
        headers: {
          Accept: "application/vnd.github+json"
        }
      });

      if (response.status === 404) {
        setMessage(ui.settings.noReleaseFound);
        return;
      }
      if (!response.ok) {
        throw new Error(`Update check failed: ${response.status}`);
      }

      const release = (await response.json()) as LatestReleaseResponse;
      const latestVersion = normalizeVersion(release.tag_name ?? "");
      if (!latestVersion) {
        setMessage(ui.settings.noReleaseFound);
        return;
      }

      if (compareVersions(latestVersion, APP_VERSION) > 0) {
        setMessage(formatTemplate(ui.settings.updateAvailable, {
          version: latestVersion,
          url: release.html_url ?? "https://github.com/xy-tsuki/deadline-panel/releases"
        }));
      } else {
        setMessage(formatTemplate(ui.settings.upToDate, { version: APP_VERSION }));
      }
    } catch {
      setMessage(ui.settings.updateCheckFailed);
    } finally {
      setIsUpdatePending(false);
    }
  }

  return (
    <section className="panel-section panel-section--settings">
      <button type="button" className="add-toggle" disabled={isOpeningSettings} onClick={() => void handleOpenSettings()}>
        <Settings aria-hidden="true" />
        <span>{ui.settings.title}</span>
      </button>

      {message && !standalone ? <p className="setting-message" role="alert">{message}</p> : null}
      {isOpen ? (
        <div className="settings-panel">
          <div className="settings-preferences">
          <div className="settings-row">
            <div>
              <p className="setting-title">{ui.settings.focusCount}</p>
              <p className="setting-copy">{ui.settings.focusCopy}</p>
            </div>
            <TopNSegments value={focusLimit} label={ui.settings.focusCount} onChange={setFocusLimit} />
          </div>

          <div className="settings-row">
            <div>
              <p className="setting-title">{ui.settings.language}</p>
              <p className="setting-copy">{ui.settings.languageCopy}</p>
            </div>
            <LiquidTextSegments value={language} label={ui.settings.language} options={languageOptions.map(value => ({ value, label: languageName(value, language) }))} onChange={setLanguage}/>
          </div>

          <AppearanceSettings part="theme" />
          <div className="settings-row settings-row--toggle">
            <label className="setting-check">
              <input
                type="checkbox"
                checked={isAutostartEnabled}
                disabled={isAutostartPending}
                onChange={(event) => void handleAutostartToggle(event.target.checked)}
              />
              <span>{ui.settings.autostart}</span>
            </label>
          </div>

          <AppearanceSettings part="behavior" />
          </div>
          <div className="settings-notifications"><NotificationSettings /></div>
          <div className="settings-actions">
            <button type="button" className="text-button" onClick={() => void showPanel().catch(error => setMessage(String(error)))}><Star aria-hidden="true"/>{({ zh: "显示面板", ja: "パネルを表示", en: "Show panel" })[resolveLanguage(language)]}</button>
            <button type="button" className="text-button" onClick={() => void handleHideFor(15)}><EyeOff aria-hidden="true"/>{ui.settings.hide15}</button>
            <button type="button" className="text-button" onClick={() => void handleHideFor(30)}><EyeOff aria-hidden="true"/>{ui.settings.hide30}</button>
            <button type="button" className="text-button" onClick={handleResetPosition}>
              <RotateCcw aria-hidden="true" />
              {ui.settings.resetPosition}
            </button>
            <button type="button" className="text-button" onClick={handleOpenDataDir}>
              <FolderOpen aria-hidden="true" />
              {ui.settings.dataDir}
            </button>
            <button type="button" className="text-button" onClick={() => void handleBackup()}>
              <Database aria-hidden="true" />
              {ui.settings.backup}
            </button>
            <button type="button" className="text-button" disabled={isUpdatePending} onClick={() => void handleCheckUpdates()}>
              <RefreshCw aria-hidden="true" />
              {ui.settings.checkUpdates}
            </button>
            <JsonFileControls />
          </div>

          {message ? <p className="setting-message">{message}</p> : null}
        </div>
      ) : null}
    </section>
  );
}

import { SettingsChrome, SettingsContent } from "./SettingsChrome";
import { installMotionTokens } from "./motion";
import { useMinuteClock } from "./useMinuteClock";
import { hasPendingPanelInteraction } from "./panelInteraction";
import { JsonFileControls } from "./JsonFileControls";
import { ToolDisclosure, useToolDisclosure } from "./ToolDisclosure";
import { listenForSyncRequests } from "./sync/owner";
import { listen } from "@tauri-apps/api/event";
import { type MouseEvent, type PointerEvent, useEffect, useMemo, useRef, useState } from "react";
import { parseCommand } from "./domain/commandParser";
import { formatTimeLeft, fromDateTimeLocalValue, toDateTimeLocalValue } from "./domain/date";
import { getCurrentTasks, getNearestDeadline } from "./domain/taskSorting";
import { type DeadlineTask, type NewTaskInput, type TaskPriority, priorityLabel } from "./domain/task";
import { type FocusLimit, selectFocusTasks, useDeadlineStore } from "./store/deadlineStore";
import { getImportPrompt, getStrings, setNativeSystemLanguage } from "./i18n";
import { loadSupabaseSyncSettings } from "./sync/supabaseSync";
import {
  getSystemLanguage,
  setWindowMaterial,
  getPanelPointerState,
  getPanelExpandDirection,
  hidePanelTemporarily,
  getPanelVisibility,
  isTauriRuntime,
  showPanelContextMenu,
  startPanelDrag,
  type PanelVisibility,
  setPanelExpanded as setNativePanelExpanded
} from "./runtime/tauri";
import { ChevronUp, Clock3, Copy, EyeOff, Plus, Trash2 } from "lucide-react";
import {
  COLLAPSE_DELAY_MS,
  COLLAPSED_HOVER_DWELL_MS,
  CLOUD_SYNC_START_DELAY_MS,
  CLOUD_SYNC_INTERVAL_MS,
  CLOUD_SYNC_EXPAND_MIN_INTERVAL_MS
} from "./appTiming";
import { CloudSyncPanel } from "./components/CloudSyncPanel";
import { FocusLimitControl } from "./components/FocusLimitControl";
import { HistoryPanel } from "./components/HistoryPanel";
import { priorityOptions, scrollPanelToTop, isInteractiveTarget, isTextEditingTarget } from "./components/panelUtils";
import { SettingsPanel } from "./components/SettingsPanel";
import { TaskComposer } from "./components/TaskComposer";
import { TaskList } from "./components/TaskList";

interface ImportPreviewRow {
  id: string;
  lineNumber: number;
  ok: boolean;
  error?: string;
  title: string;
  dueAt: string;
  priority: TaskPriority;
  notes: string;
}

export function App() {
  const [isExpanded, setIsExpanded] = useState(false);
  const [expandDirection, setExpandDirection] = useState<"up" | "down">("up");
  const collapseTimerRef = useRef<number | null>(null);
  const animationTimerRef = useRef<number | null>(null);
  const collapsedHoverTimerRef = useRef<number | null>(null);
  const lastAutoHiddenRef = useRef(false);
  const isDraggingPanelRef = useRef(false);
  const cloudSyncInFlightRef = useRef(false);
  const lastCloudSyncAtRef = useRef(0);
  const requestedRole = new URLSearchParams(window.location.search).get("window");
  const windowRole = requestedRole === "settings" ? "settings" : requestedRole === "panel" ? "panel" : "strip";
  const isPanelWindow = windowRole !== "strip";
  const appearance = useDeadlineStore((state) => state.appearance);
  const materialRequest = useRef(0);
  const tasks = useDeadlineStore((state) => state.tasks);
  const focusLimit = useDeadlineStore((state) => state.focusLimit);
  const isLoading = useDeadlineStore((state) => state.isLoading);
  const taskError = useDeadlineStore((state) => state.error);
  const notificationError = useDeadlineStore((state) => state.notificationError);
  const error = [taskError, notificationError].filter(Boolean).join("\n") || null;
  const commandMessage = useDeadlineStore((state) => state.commandMessage);
  const clearCommandMessage = useDeadlineStore((state) => state.clearCommandMessage);
  const load = useDeadlineStore((state) => state.load);
  const syncWithCloud = useDeadlineStore((state) => state.syncWithCloud);

  useEffect(() => {
    installMotionTokens();
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const request = ++materialRequest.current;
      document.documentElement.dataset.theme = appearance.theme === "system" ? (media.matches ? "dark" : "light") : appearance.theme;
      document.documentElement.dataset.lowPower = String(appearance.lowPowerMode);
      if (isTauriRuntime()) {
        const theme = document.documentElement.dataset.theme;
        void setWindowMaterial(theme === "dark", appearance.lowPowerMode).then(mode => {
          if (request === materialRequest.current && document.documentElement.dataset.theme === theme) document.documentElement.dataset.material = mode;
        }).catch(error => { if (request === materialRequest.current && document.documentElement.dataset.theme === theme) document.documentElement.dataset.material = "compatibility"; console.error("Desktop material request failed", error); });
      }
    };
    apply(); media.addEventListener("change", apply);
    return () => { ++materialRequest.current; media.removeEventListener("change", apply); };
  }, [appearance.theme, appearance.lowPowerMode]);


  useEffect(() => {
    const pointer = () => { document.documentElement.dataset.input = "pointer"; };
    const keyboard = () => { document.documentElement.dataset.input = "keyboard"; };
    document.addEventListener("pointerdown", pointer, true);
    document.addEventListener("keydown", keyboard, true);
    return () => { document.removeEventListener("pointerdown", pointer, true); document.removeEventListener("keydown", keyboard, true); };
  }, []);

  const focusTasks = useMemo(() => selectFocusTasks(tasks, focusLimit), [focusLimit, tasks]);
  const nearest = useMemo(() => getNearestDeadline(tasks), [tasks]);
  const currentTasks = useMemo(() => getCurrentTasks(tasks), [tasks]);

  useEffect(() => {
    if (!isTauriRuntime() || !isPanelWindow) return;
    let disposed = false;
    let stop: (() => void) | undefined;
    void listen<"up" | "down">("deadline-panel-direction", ({ payload }) => {
      if (!disposed) setExpandDirection(payload);
    }).then(async unlisten => {
      if (disposed) { unlisten(); return; }
      stop = unlisten;
      const result = await getPanelExpandDirection();
      if (!disposed) setExpandDirection(result.direction);
    });
    return () => { disposed = true; stop?.(); };
  }, [isPanelWindow]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let unlistenNotifications: (() => void) | undefined;
    let unlistenMaterial: (() => void) | undefined;
    async function initialize() {
      if (isTauriRuntime()) {
        const stop = await listen<number>("deadline-state-changed", () => void load({ silent: true }));
        if (disposed) { stop(); return; }
        unlisten = stop;
        const stopNotifications = await listen<string>("deadline-notification-error", ({ payload }) => useDeadlineStore.setState({ notificationError: payload || null }));
        if (disposed) { stopNotifications(); return; }
        unlistenNotifications = stopNotifications;
        const stopMaterial = await listen<string>("deadline-material-failed", ({ payload }) => {
          ++materialRequest.current;
          document.documentElement.dataset.material = "compatibility";
          console.error("Glass renderer recovered to theme color", payload);
        });
        if (disposed) { stopMaterial(); return; }
        unlistenMaterial = stopMaterial;
        setNativeSystemLanguage(await getSystemLanguage().catch(() => ""));
      }
      if (!disposed) await load();
    }
    void initialize();
    return () => { disposed = true; unlisten?.(); unlistenNotifications?.(); unlistenMaterial?.(); };
  }, [load]);

  useEffect(() => {
    if (!isTauriRuntime() || isPanelWindow) return;
    let disposed = false;
    let stop: (() => void) | undefined;
    void listenForSyncRequests((silent) => syncWithCloud({ silent })).then((unlisten) => {
      if (disposed) unlisten(); else stop = unlisten;
    });
    return () => { disposed = true; stop?.(); };
  }, [isPanelWindow, syncWithCloud]);

  async function runSilentCloudSync(minIntervalMs = 0) {
    const now = Date.now();
    if (isLoading || cloudSyncInFlightRef.current) return;
    if (minIntervalMs > 0 && now - lastCloudSyncAtRef.current < minIntervalMs) return;

    cloudSyncInFlightRef.current = true;
    lastCloudSyncAtRef.current = now;
    try {
      const settings = await loadSupabaseSyncSettings();
      if (settings.url && settings.anonKey && settings.syncCode) await syncWithCloud({ silent: true });
    } catch {
      // The store keeps the failure; the next scheduled attempt may retry.
    } finally {
      cloudSyncInFlightRef.current = false;
    }
  }

  useEffect(() => {
    if (isLoading || isPanelWindow) return;

    let isMounted = true;

    async function runSilentSync() {
      if (!isMounted) return;
      await runSilentCloudSync();
    }

    const startupTimer = window.setTimeout(() => void runSilentSync(), CLOUD_SYNC_START_DELAY_MS);
    const interval = window.setInterval(() => void runSilentSync(), CLOUD_SYNC_INTERVAL_MS);

    return () => {
      isMounted = false;
      window.clearTimeout(startupTimer);
      window.clearInterval(interval);
    };
  }, [isLoading, isPanelWindow, syncWithCloud]);

  useEffect(() => {
    if (!commandMessage) return;

    const timer = window.setTimeout(() => {
      clearCommandMessage();
    }, 3200);
    return () => window.clearTimeout(timer);
  }, [clearCommandMessage, commandMessage]);

  useEffect(() => {
    return () => {
      if (collapseTimerRef.current !== null) {
        window.clearTimeout(collapseTimerRef.current);
      }
      if (animationTimerRef.current !== null) {
        window.clearTimeout(animationTimerRef.current);
      }
      if (collapsedHoverTimerRef.current !== null) {
        window.clearTimeout(collapsedHoverTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime() || windowRole === "settings") return;
    let disposed = false;
    let stop: (() => void) | undefined;
    const apply = (state: PanelVisibility) => {
      if (disposed) return;
      lastAutoHiddenRef.current = !state.visible;
      isDraggingPanelRef.current = state.dragging;
      setIsExpanded(state.expanded);
      setExpandDirection(state.direction);
      if (state.dragging || !state.expanded) {
        clearCollapseTimer();
        clearAnimationTimer();
        clearCollapsedHoverTimer();
      }
    };
    // Fullscreen visibility belongs to the native process. Its timer keeps
    // running even when Windows suspends timers in a hidden WebView.
    void listen<PanelVisibility>("deadline-panel-visibility", ({ payload }) => apply(payload))
      .then(async unlisten => {
        if (disposed) { unlisten(); return; }
        stop = unlisten;
        apply(await getPanelVisibility());
      }).catch(error => console.error("Panel visibility sync failed", error));
    return () => {
      disposed = true;
      stop?.();
    };
  }, [windowRole]);


  function clearAnimationTimer() {
    if (animationTimerRef.current !== null) {
      window.clearTimeout(animationTimerRef.current);
      animationTimerRef.current = null;
    }
  }

  function clearCollapsedHoverTimer() {
    if (collapsedHoverTimerRef.current !== null) {
      window.clearTimeout(collapsedHoverTimerRef.current);
      collapsedHoverTimerRef.current = null;
    }
  }

  function clearCollapseTimer() {
    if (collapseTimerRef.current !== null) {
      window.clearTimeout(collapseTimerRef.current);
      collapseTimerRef.current = null;
    }
  }

  function scheduleCollapseWhenPointerLeavesWindow(delayMs = COLLAPSE_DELAY_MS) {
    clearCollapseTimer();
    if (isDraggingPanelRef.current) return;
    collapseTimerRef.current = window.setTimeout(() => {
      collapseTimerRef.current = null;
      void collapseIfPointerOutsideWindow();
    }, delayMs);
  }

  async function collapseIfPointerOutsideWindow() {
    if (isDraggingPanelRef.current) return;
    if (hasPendingPanelInteraction()) { scheduleCollapseWhenPointerLeavesWindow(); return; }
    if (document.activeElement instanceof HTMLElement && document.activeElement.matches("input, textarea, select, [contenteditable=true]")) return;
    if (isTauriRuntime()) {
      try {
        const state = await getPanelPointerState();
        if (state?.inWindow) {
          scheduleCollapseWhenPointerLeavesWindow(180);
          return;
        }
      } catch {
        // Fall through to normal collapse if native pointer state is unavailable.
      }
    }

    collapsePanel();
  }

  async function expandPanel() {
    clearCollapseTimer();
    clearAnimationTimer();
    clearCollapsedHoverTimer();
    void runSilentCloudSync(CLOUD_SYNC_EXPAND_MIN_INTERVAL_MS);

    const result = await setNativePanelExpanded(true);
    setExpandDirection(result.direction);
    setIsExpanded(result.expanded ?? true);
  }

  function collapsePanel() {
    if (isDraggingPanelRef.current) return;
    clearAnimationTimer();
    setIsExpanded(false);
    void (async () => {
      const result = await setNativePanelExpanded(false);
      setExpandDirection(result.direction);
      animationTimerRef.current = null;
    })();
  }

  async function handleStripPointerEnter() {
    clearCollapseTimer();
    if (isExpanded || lastAutoHiddenRef.current || isDraggingPanelRef.current) return;

    if (!isTauriRuntime()) {
      void expandPanel();
      return;
    }

    clearCollapsedHoverTimer();
    try {
      const state = await getPanelPointerState();
      if (!state?.inTrigger) return;
    } catch {
      return;
    }

    collapsedHoverTimerRef.current = window.setTimeout(() => {
      collapsedHoverTimerRef.current = null;
      if (!isExpanded && !lastAutoHiddenRef.current && !isDraggingPanelRef.current) {
        void (async () => {
          try {
            const state = await getPanelPointerState();
            if (!state?.inTrigger) return;
          } catch {
            return;
          }
          void expandPanel();
        })();
      }
    }, COLLAPSED_HOVER_DWELL_MS);
  }

  function handleStripPointerLeave() {
    clearCollapsedHoverTimer();
    if (!isExpanded) return;

    scheduleCollapseWhenPointerLeavesWindow();
  }

  function handlePanelPointerEnter() {
    clearCollapseTimer();
  }

  function handlePanelPointerLeave() {
    scheduleCollapseWhenPointerLeavesWindow();
  }

  async function handleHideTemporarily() {
    clearCollapseTimer();
    clearAnimationTimer();
    clearCollapsedHoverTimer();
    setIsExpanded(false);
    const result = await setNativePanelExpanded(false);
    setExpandDirection(result.direction);
    await hidePanelTemporarily();
  }

  function handlePanelContextMenu(event: MouseEvent<HTMLElement>) {
    if (isTextEditingTarget(event.target)) return;

    event.preventDefault();
    clearCollapsedHoverTimer();
    void showPanelContextMenu();
  }

  async function handleCollapsedDragStart(event: PointerEvent<HTMLElement>) {
    if (event.button !== 0 || isPanelWindow || isInteractiveTarget(event.target)) return;

    event.preventDefault();
    clearCollapseTimer();
    clearAnimationTimer();
    clearCollapsedHoverTimer();
    isDraggingPanelRef.current = true;
    const markDragDone = () => {
      isDraggingPanelRef.current = false;
      window.removeEventListener("pointerup", markDragDone);
      window.removeEventListener("mouseup", markDragDone);
    };
    window.addEventListener("pointerup", markDragDone, { once: true });
    window.addEventListener("mouseup", markDragDone, { once: true });

    // The native drag entry preserves expansion and moves both windows.
    if (isDraggingPanelRef.current) {
      try {
        await startPanelDrag();
      } catch (error) {
        markDragDone();
        console.error("Panel drag failed", error);
      }
    }
  }

  if (windowRole === "settings") {
    return <main className="settings-window">
      <SettingsContent>
      <h1>Deadline Panel</h1>
      {error ? <p className="error-message" role="alert">{error}</p> : null}
      <SettingsPanel standalone />
      </SettingsContent>
      <SettingsChrome />
    </main>;
  }

  if (isPanelWindow) {
    return (
      <main className="desktop-stage desktop-stage--panel">
        <section
          className={["panel-window", expandDirection === "down" ? "panel-window--open-down" : ""].filter(Boolean).join(" ")}
          onPointerEnter={handlePanelPointerEnter}
          onPointerLeave={handlePanelPointerLeave}
          onFocusCapture={clearCollapseTimer}
          onBlurCapture={() => scheduleCollapseWhenPointerLeavesWindow()}
          onContextMenu={handlePanelContextMenu}
          aria-label="Deadline Panel"
        >
          <ExpandedPanel
            currentTasks={currentTasks}
            focusTasks={focusTasks}
            focusLimit={focusLimit}
            error={error}
            message={commandMessage}
            onHideTemporarily={handleHideTemporarily}
          />
        </section>
      </main>
    );
  }

  return (
    <main className="desktop-stage desktop-stage--strip">
      <section
        className="strip-window"
        onPointerEnter={handleStripPointerEnter}
        onPointerLeave={handleStripPointerLeave}
        onContextMenu={handlePanelContextMenu}
        aria-label="Deadline Panel"
      >
        <CollapsedStrip
          currentTasks={currentTasks}
          total={focusLimit}
          nearest={nearest}
          isLoading={isLoading}
          onStartDrag={(event) => void handleCollapsedDragStart(event)}
        />
      </section>
    </main>
  );
}

function CollapsedStrip({
  currentTasks,
  total,
  nearest,
  isLoading,
  onStartDrag
}: {
  currentTasks: DeadlineTask[];
  total: number;
  nearest?: DeadlineTask;
  isLoading: boolean;
  onStartDrag: (event: PointerEvent<HTMLElement>) => void;
}) {
  const now = useMinuteClock();
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);
  const summary = isLoading
    ? ui.panel.restoring
    : currentTasks.length > 0
      ? `${ui.panel.currentPrefix} | ${currentTasks.map((task) => task.title).join(" + ")}（${formatTimeLeft(currentTasks[0].dueAt, new Date(now), language)}）`
      : nearest
        ? `Top ${total} | ${nearest.title}（${formatTimeLeft(nearest.dueAt, new Date(now), language)}）`
        : ui.panel.emptyCollapsed;

  return (
    <div className="collapsed-strip" onPointerDown={onStartDrag}>
      <Clock3 aria-hidden="true" />
      <span>{summary}</span>
      <ChevronUp aria-hidden="true" />
    </div>
  );
}

function ExpandedPanel({
  currentTasks,
  focusTasks,
  focusLimit,
  error,
  message,
  onHideTemporarily
}: {
  currentTasks: DeadlineTask[];
  focusTasks: DeadlineTask[];
  focusLimit: FocusLimit;
  error: string | null;
  message: string | null;
  onHideTemporarily: () => void;
}) {
  const now = useMinuteClock();
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);
  const firstReminder = currentTasks[0] ?? focusTasks[0];

  return (
    <div className="expanded-panel">
      {error ? <div className="notice notice--error">{error}</div> : null}
      {message ? <div className="notice">{message}</div> : null}

      <section className="panel-section panel-section--focus">
        <div className="focus-topline">
          <p className="section-label">{currentTasks.length > 0 ? ui.panel.inProgress : ui.panel.nearestDeadline}</p>
          <button type="button" className="icon-button icon-button--quiet" title={ui.panel.hideTemporarily} onClick={onHideTemporarily}>
            <EyeOff aria-hidden="true" />
          </button>
        </div>
        {firstReminder ? (
          <>
            <h1>{firstReminder.title}</h1>
            <div className="focus-meta">
              <span>{currentTasks.length > 0 ? ui.panel.currentTask : ui.panel.nearestDeadline}</span>
              <span>{formatTimeLeft(firstReminder.dueAt, new Date(now), language)}</span>
              <span className={`priority-pill priority-pill--${firstReminder.priority}`}>{priorityLabel[firstReminder.priority]}</span>
            </div>
            {currentTasks.length > 1 ? (
              <div className="current-stack">
                {currentTasks.slice(1).map((task) => (
                  <span key={task.id}>{task.title}</span>
                ))}
              </div>
            ) : null}
          </>
        ) : (
          <p className="empty-text">{ui.panel.noUrgentDeadline}</p>
        )}
      </section>

      <section className="panel-section">
        <div className="section-heading">
          <p className="section-label">{ui.panel.recentDeadline}</p>
          <FocusLimitControl selected={focusLimit} />
        </div>
        <TaskList tasks={focusTasks} />
      </section>

      <ToolDisclosure><TaskComposer />
      <HistoryPanel />
      <CloudSyncPanel />
      <SettingsPanel />
      <ImportPanel /></ToolDisclosure>
    </div>
  );
}

function ImportPanel() {
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);

  const bulkAddTasks = useDeadlineStore((state) => state.bulkAddTasks);

  const runCommand = useDeadlineStore((state) => state.runCommand);
  const clearCommandMessage = useDeadlineStore((state) => state.clearCommandMessage);
  const [isOpen, setIsOpen] = useToolDisclosure("import");
  const [rawImport, setRawImport] = useState("");
  const [previewRows, setPreviewRows] = useState<ImportPreviewRow[]>([]);
  const [localMessage, setLocalMessage] = useState<string | null>(null);

  const importPanelRef = useRef<HTMLDivElement | null>(null);
  const previewRef = useRef<HTMLDivElement | null>(null);

  async function copyPrompt() {
    try {
      await navigator.clipboard.writeText(getImportPrompt(language));
      setLocalMessage(ui.import.promptCopied);
    } catch {
      setLocalMessage(ui.import.promptCopyFailed);
    }
  }

  function parsePreview() {
    clearCommandMessage();
    const lines = rawImport
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean);

    if (lines.length === 0) {
      setPreviewRows([]);
      setLocalMessage(ui.import.pasteFirst);
      return;
    }

    const rows = lines.map((line, index): ImportPreviewRow => {
      const result = parseCommand(line);
      if (!result.ok || !result.command) {
        return emptyPreviewRow(index + 1, result.error ?? ui.import.unknownCommand);
      }

      if (result.command.kind !== "add") {
        return emptyPreviewRow(index + 1, ui.import.addOnly);
      }

      return {
        id: crypto.randomUUID(),
        lineNumber: index + 1,
        ok: true,
        title: result.command.payload.title,
        dueAt: result.command.payload.dueAt,
        priority: result.command.payload.priority,
        notes: result.command.payload.notes ?? ""
      };
    });

    setPreviewRows(rows);
    scrollImportContentIntoView();
    setLocalMessage(rows.some((row) => !row.ok) ? ui.import.fixBeforeImport : ui.import.previewReady);
  }

  async function executeSingleCommand() {
    if (!rawImport.trim()) return;
    if (!await runCommand(rawImport.trim())) return;
    setPreviewRows([]);
    setRawImport("");
    setIsOpen(false);
    scrollPanelToTop();
  }

  async function confirmImport() {
    const inputs: NewTaskInput[] = previewRows
      .filter((row) => row.ok && row.title.trim() && row.dueAt)
      .map((row) => ({
        title: row.title,
        dueAt: row.dueAt,
        priority: row.priority,
        notes: row.notes,
        source: "command"
      }));

    if (inputs.length === 0) {
      setLocalMessage(ui.import.nothingToImport);
      return;
    }

    if (!await bulkAddTasks(inputs)) return;
    setRawImport("");
    setPreviewRows([]);
    setLocalMessage(null);
    setIsOpen(false);
    scrollPanelToTop();
  }

  function updatePreviewRow(id: string, fields: Partial<ImportPreviewRow>) {
    setPreviewRows((rows) => rows.map((row) => (row.id === id ? { ...row, ...fields } : row)));
  }

  function deletePreviewRow(id: string) {
    setPreviewRows((rows) => rows.filter((row) => row.id !== id));
  }

  function handleImportToggle() {
    setIsOpen((value) => {
      const next = !value;
      if (next) {
        scrollImportContentIntoView();
      }
      return next;
    });
  }

  function scrollImportContentIntoView() {
    window.requestAnimationFrame(() => {
      window.requestAnimationFrame(() => {
        const target = previewRef.current ?? importPanelRef.current;
        target?.scrollIntoView({ block: "end", behavior: document.documentElement.dataset.lowPower === "true" ? "auto" : "smooth" });
      });
    });
  }

  return (
    <section className="panel-section panel-section--command">
      <div className="import-toolbar">
        <button type="button" className="add-toggle" onClick={handleImportToggle}>
          <Plus aria-hidden="true" />
          <span>{ui.import.title}</span>
        </button>
        <button type="button" className="text-button" onClick={() => void copyPrompt()}>
          <Copy aria-hidden="true" />
          {ui.import.copyPrompt}
        </button>
        <JsonFileControls />
      </div>

      {isOpen ? (
        <div className="import-panel" ref={importPanelRef}>
          <textarea
            value={rawImport}
            onChange={(event) => {
              setRawImport(event.target.value);
              clearCommandMessage();
            }}
            placeholder='/add title="Graph Mining Quiz" due="2026-06-23 23:59" priority="high"'
          />
          <div className="import-actions">
            <button type="button" className="primary-button" onClick={parsePreview}>
              {ui.import.parsePreview}
            </button>
            <button type="button" className="text-button" onClick={() => void executeSingleCommand()}>
              {ui.import.runCommand}
            </button>
          </div>

          {previewRows.length > 0 ? (
            <div className="import-preview" ref={previewRef}>
              {previewRows.map((row) =>
                row.ok ? (
                  <div className="preview-row" key={row.id}>
                    <span className="preview-line">{row.lineNumber}</span>
                    <input value={row.title} onChange={(event) => updatePreviewRow(row.id, { title: event.target.value })} />
                    <input
                      type="datetime-local"
                      value={toDateTimeLocalValue(row.dueAt)}
                      onChange={(event) => {
                        if (event.target.value) {
                          updatePreviewRow(row.id, { dueAt: fromDateTimeLocalValue(event.target.value) });
                        }
                      }}
                    />
                    <select
                      value={row.priority}
                      onChange={(event) => updatePreviewRow(row.id, { priority: event.target.value as TaskPriority })}
                    >
                      {priorityOptions.map((option) => (
                        <option key={option} value={option}>
                          {option}
                        </option>
                      ))}
                    </select>
                    <button type="button" className="icon-button preview-delete" title={ui.common.remove} onClick={() => deletePreviewRow(row.id)}>
                      <Trash2 aria-hidden="true" />
                    </button>
                    <input value={row.notes} onChange={(event) => updatePreviewRow(row.id, { notes: event.target.value })} placeholder={ui.import.notes} />
                  </div>
                ) : (
                  <div className="preview-row preview-row--error" key={row.id}>
                    <span className="preview-line">{row.lineNumber}</span>
                    <p>{row.error}</p>
                    <button type="button" className="icon-button preview-delete" title={ui.common.remove} onClick={() => deletePreviewRow(row.id)}>
                      <Trash2 aria-hidden="true" />
                    </button>
                  </div>
                )
              )}
              <button type="button" className="primary-button" onClick={() => void confirmImport()}>
                {ui.import.confirmImport}
              </button>
            </div>
          ) : null}
        </div>
      ) : null}
      {localMessage ? <p className="command-message">{localMessage}</p> : null}
    </section>
  );
}

function emptyPreviewRow(lineNumber: number, error: string): ImportPreviewRow {
  return {
    id: crypto.randomUUID(),
    lineNumber,
    ok: false,
    error,
    title: "",
    dueAt: "",
    priority: "medium",
    notes: ""
  };
}

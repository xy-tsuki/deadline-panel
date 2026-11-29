import { useMinuteClock } from "../useMinuteClock";
import { ToolDisclosure } from "../ToolDisclosure";
import { formatTimeLeft } from "../domain/date";
import { type DeadlineTask, priorityLabel } from "../domain/task";
import { type FocusLimit, useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import { EyeOff } from "lucide-react";
import { CloudSyncPanel } from "./CloudSyncPanel";
import { FocusLimitControl } from "./FocusLimitControl";
import { HistoryPanel } from "./HistoryPanel";
import { ImportPanel } from "./ImportPanel";
import { SettingsPanel } from "./SettingsPanel";
import { TaskComposer } from "./TaskComposer";
import { TaskList } from "./TaskList";

export function ExpandedPanel({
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

import { useToolDisclosure } from "../ToolDisclosure";
import { useMemo } from "react";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import { History } from "lucide-react";
import { TaskRow } from "./TaskRow";

export function HistoryPanel() {
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);
  const tasks = useDeadlineStore((state) => state.tasks);
  const restoreTask = useDeadlineStore((state) => state.restoreTask);
  const deleteTask = useDeadlineStore((state) => state.deleteTask);
  const [isOpen, setIsOpen] = useToolDisclosure("history");
  const completedTasks = useMemo(
    () =>
      [...tasks]
        .filter((task) => task.status === "completed")
        .sort((a, b) => new Date(b.completedAt ?? b.updatedAt).getTime() - new Date(a.completedAt ?? a.updatedAt).getTime()),
    [tasks]
  );

  return (
    <section className="panel-section">
      <button type="button" className="add-toggle" onClick={() => setIsOpen((value) => !value)}>
        <History aria-hidden="true" />
        <span>{ui.history.title}</span>
        <span className="count-badge">{completedTasks.length}</span>
      </button>
      {isOpen ? (
        <div className="history-list">
          {completedTasks.length === 0 ? (
            <p className="empty-text">{ui.history.empty}</p>
          ) : (
            <ol className="task-list">{completedTasks.map(task => <TaskRow key={task.id} task={task}/>)}</ol>
          )}
        </div>
      ) : null}
    </section>
  );
}

import { type DeadlineTask } from "../domain/task";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import { TaskRow } from "./TaskRow";

export function TaskList({ tasks }: { tasks: DeadlineTask[] }) {
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);

  if (tasks.length === 0) {
    return <p className="empty-text">{ui.panel.emptyTaskList}</p>;
  }

  return (
    <ol className="task-list">
      {tasks.map((task, index) => (
        <TaskRow key={task.id} task={task} index={index + 1} />
      ))}
    </ol>
  );
}

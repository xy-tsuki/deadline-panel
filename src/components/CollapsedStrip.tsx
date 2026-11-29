import { useMinuteClock } from "../useMinuteClock";
import { type PointerEvent } from "react";
import { formatTimeLeft } from "../domain/date";
import { type DeadlineTask } from "../domain/task";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import { ChevronUp, Clock3 } from "lucide-react";

export function CollapsedStrip({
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

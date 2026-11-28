import { useMinuteClock } from "../useMinuteClock";
import { useEffect, useRef, useState } from "react";
import { formatDue, formatTimeLeft, fromDateTimeLocalValue, toDateTimeLocalValue } from "../domain/date";
import { type DeadlineTask, type TaskPriority, priorityLabel } from "../domain/task";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import { Check, CalendarClock, ChevronDown, RotateCcw, Star, Trash2 } from "lucide-react";
import { priorityOptions } from "./panelUtils";
import { addDays, getDueTone } from "../domain/dueDate";

export function TaskRow({ task, index }: { task: DeadlineTask; index?: number }) {
  const now = useMinuteClock();
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);
  const updateTask = useDeadlineStore((state) => state.updateTask);
  const completeTask = useDeadlineStore((state) => state.completeTask);
  const restoreTask = useDeadlineStore((state) => state.restoreTask);
  const completed = task.status === "completed";
  const postponeTask = useDeadlineStore((state) => state.postponeTask);
  const toggleCurrentTask = useDeadlineStore((state) => state.toggleCurrentTask);
  const deleteTask = useDeadlineStore((state) => state.deleteTask);
  const [isEditingTitle, setIsEditingTitle] = useState(false);
  const [isEditingDue, setIsEditingDue] = useState(false);
  const [draftTitle, setDraftTitle] = useState(task.title);
  const [isEditingNotes, setIsEditingNotes] = useState(false);
  const [draftNotes, setDraftNotes] = useState(task.notes);
  const editBusyRef = useRef(false);
  const editCancelledRef = useRef(false);
  const [draftDue, setDraftDue] = useState(() => toDateTimeLocalValue(task.dueAt));
  const [postponeMode, setPostponeMode] = useState<"closed" | "menu" | "custom">("closed");
  const [priorityMenuOpen, setPriorityMenuOpen] = useState(false);
  const [customDue, setCustomDue] = useState(() => toDateTimeLocalValue(addDays(task.dueAt, 1)));
  const compactNotes = task.notes.trim();

  useEffect(() => {
    if (!isEditingTitle) setDraftTitle(task.title);
  }, [task.title, isEditingTitle]);

  useEffect(() => {
    if (!isEditingDue) setDraftDue(toDateTimeLocalValue(task.dueAt));
    setCustomDue(toDateTimeLocalValue(addDays(task.dueAt, 1)));
  }, [task.dueAt, isEditingDue]);

  useEffect(() => { if (!isEditingNotes) setDraftNotes(task.notes); }, [task.notes, isEditingNotes]);

  async function commitNotes() {
    if (editBusyRef.current || editCancelledRef.current) return;
    editBusyRef.current = true;
    try {
      const notes = draftNotes.trim();
      if (notes !== task.notes && !await updateTask(task.id, { notes })) return;
      setIsEditingNotes(false);
    } finally { editBusyRef.current = false; }
  }

  async function commitTitle() {
    if (editBusyRef.current || editCancelledRef.current) return;
    editBusyRef.current = true;
    try {
    const title = draftTitle.trim();
    if (!title) {
      setDraftTitle(task.title);
      return;
    }
    if (title !== task.title) {
      if (!await updateTask(task.id, { title })) return;
    }
    setIsEditingTitle(false);
    } catch (error) { useDeadlineStore.setState({ error: String(error) }); }
    finally { editBusyRef.current = false; }
  }

  async function commitDue() {
    if (editBusyRef.current || editCancelledRef.current) return;
    editBusyRef.current = true;
    try {
    if (!draftDue) {
      setDraftDue(toDateTimeLocalValue(task.dueAt));
      return;
    }
    const dueAt = fromDateTimeLocalValue(draftDue);
    if (dueAt !== task.dueAt) {
      if (!await updateTask(task.id, { dueAt })) return;
    }
    setIsEditingDue(false);
    } catch (error) { useDeadlineStore.setState({ error: String(error) }); }
    finally { editBusyRef.current = false; }
  }

  async function handlePostpone(dueAt: string) {
    if (!await postponeTask(task.id, dueAt)) return;
    setPostponeMode("closed");
  }

  async function handlePriorityChange(priority: TaskPriority) {
    if (priority !== task.priority) {
      if (!await updateTask(task.id, { priority })) return;
    }
    setPriorityMenuOpen(false);
  }

  return (
    <li className={`task-row task-row--${task.priority} task-row--due-${getDueTone(task.dueAt)} ${task.isCurrent ? "task-row--current" : ""}`}>
      <span className="task-index">{index ?? <Check aria-hidden="true" size={13}/>}</span>
      <div className="task-copy">
        {isEditingTitle ? (
          <input
            className="inline-edit inline-edit--title"
            autoFocus
            value={draftTitle}
            onChange={(event) => setDraftTitle(event.target.value)}
            onBlur={() => void commitTitle()}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.nativeEvent.isComposing) void commitTitle();
              if (event.key === "Escape") {
                editCancelledRef.current = true;
                setDraftTitle(task.title);
                setIsEditingTitle(false);
              }
            }}
          />
        ) : (
          <button type="button" className="task-title task-title-button" onClick={() => { editCancelledRef.current = false; setIsEditingTitle(true); }}>
            {task.title}
          </button>
        )}

        {isEditingDue ? (
          <input
            className="inline-edit inline-edit--due"
            type="datetime-local"
            autoFocus
            value={draftDue}
            onChange={(event) => setDraftDue(event.target.value)}
            onBlur={() => void commitDue()}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.nativeEvent.isComposing) void commitDue();
              if (event.key === "Escape") {
                editCancelledRef.current = true;
                setDraftDue(toDateTimeLocalValue(task.dueAt));
                setIsEditingDue(false);
              }
            }}
          />
        ) : (
          <button type="button" className="task-due task-due-button" onClick={() => { editCancelledRef.current = false; setIsEditingDue(true); }}>
            {ui.task.due}
            {formatDue(task.dueAt, language)}
          </button>
        )}
        {isEditingNotes ? <input className="inline-edit task-note" autoFocus aria-label={ui.import.notes} value={draftNotes}
          onChange={(event) => setDraftNotes(event.target.value)} onBlur={() => void commitNotes()}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing) void commitNotes();
            if (event.key === "Escape") { editCancelledRef.current = true; setDraftNotes(task.notes); setIsEditingNotes(false); }
          }} /> : <button type="button" className="task-note task-note-button" title={compactNotes || ui.import.notes}
          onClick={() => { editCancelledRef.current = false; setIsEditingNotes(true); }}>{compactNotes || ui.import.notes}</button>}
      </div>
      <div className="task-side">
        <span>{formatTimeLeft(task.dueAt, new Date(now), language)}</span>
        <div className="priority-control">
          <button
            type="button"
            className={`priority-pill priority-pill--${task.priority}`}
            disabled={completed}
            onClick={() => setPriorityMenuOpen((value) => !value)}
          >
            {priorityLabel[task.priority]}
          </button>
          {priorityMenuOpen ? (
            <div className="priority-menu">
              {priorityOptions.map((option) => (
                <button
                  key={option}
                  type="button"
                  className={option === task.priority ? "priority-menu__item priority-menu__item--active" : "priority-menu__item"}
                  onClick={() => void handlePriorityChange(option)}
                >
                  {option}
                </button>
              ))}
            </div>
          ) : null}
        </div>
        <span className="task-status">{ui.status[task.status]}</span>
      </div>
      <div className="task-actions" aria-label={`${task.title} ${ui.common.actions}`}>
        {!completed ? <button
          type="button"
          className={`icon-button ${task.isCurrent ? "icon-button--active" : ""}`}
          title={task.isCurrent ? ui.common.cancelCurrent : ui.common.setCurrent}
          onClick={() => void toggleCurrentTask(task.id)}
        >
          <Star aria-hidden="true" />
        </button> : null}
        <button type="button" className="icon-button" title={completed ? ui.common.restore : ui.common.complete} onClick={() => void (completed ? restoreTask(task.id) : completeTask(task.id))}>
          {completed ? <RotateCcw aria-hidden="true" /> : <Check aria-hidden="true" />}
        </button>
        <button type="button" className="icon-button" title={ui.common.delete} onClick={() => void deleteTask(task.id)}>
          <Trash2 aria-hidden="true" />
        </button>
        {!completed ? <div className="postpone-control">
          <button
            type="button"
            className="text-button"
            aria-expanded={postponeMode !== "closed"}
            onClick={() => setPostponeMode((value) => (value === "closed" ? "menu" : "closed"))}
          >
            <CalendarClock aria-hidden="true" />{ui.task.postponed}<ChevronDown aria-hidden="true" />
          </button>
          {postponeMode !== "closed" ? (
            <div className="postpone-menu">
              {postponeMode === "menu" ? (
                <>
                  <button type="button" onClick={() => void handlePostpone(addDays(task.dueAt, 1))}>
                    +1天
                  </button>
                  <button type="button" onClick={() => void handlePostpone(addDays(task.dueAt, 3))}>
                    +3天
                  </button>
                  <button type="button" onClick={() => void handlePostpone(addDays(task.dueAt, 7))}>
                    +7天
                  </button>
                  <button type="button" onClick={() => setPostponeMode("custom")}>
                    {ui.task.custom}
                  </button>
                </>
              ) : (
                <>
                  <input type="datetime-local" value={customDue} onChange={(event) => setCustomDue(event.target.value)} />
                  <button type="button" onClick={() => void handlePostpone(fromDateTimeLocalValue(customDue))}>
                    {ui.common.save}
                  </button>
                </>
              )}
            </div>
          ) : null}
        </div> : null}
      </div>
    </li>
  );
}

import { useToolDisclosure } from "../ToolDisclosure";
import { type FormEvent, useRef, useState } from "react";
import { parseQuickAdd } from "../domain/quickAddParser";
import { formatDue, fromDateTimeLocalValue, toDateTimeLocalValue } from "../domain/date";
import { type NewTaskInput, type TaskPriority, priorityLabel } from "../domain/task";
import { useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";
import { Plus } from "lucide-react";
import { priorityOptions, scrollPanelToTop } from "./panelUtils";

export function TaskComposer() {
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);
  const addTask = useDeadlineStore((state) => state.addTask);
  const [isOpen, setIsOpen] = useToolDisclosure("add");
  const [quickInput, setQuickInput] = useState("");
  const [quickPreview, setQuickPreview] = useState<NewTaskInput | null>(null);
  const [quickMessage, setQuickMessage] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const [notes, setNotes] = useState("");
  const [dueAt, setDueAt] = useState(() => toDateTimeLocalValue(new Date(Date.now() + 2 * 24 * 60 * 60 * 1000).toISOString()));
  const [priority, setPriority] = useState<TaskPriority>("medium");
  const [isSaving, setIsSaving] = useState(false);
  const saving = useRef(false);

  function handleQuickParse() {
    const result = parseQuickAdd(quickInput);
    if (!result.ok || !result.input) {
      setQuickPreview(null);
      setQuickMessage(result.error ? ui.add.quickErrors[result.error] : ui.add.quickError);
      return;
    }

    setQuickPreview(result.input);
    setQuickMessage(ui.add.quickReady);
  }

  async function handleQuickConfirm() {
    if (!quickPreview || saving.current) return;
    saving.current = true; setIsSaving(true);
    try {
    if (!await addTask(quickPreview)) return;
    setQuickInput("");
    setQuickPreview(null);
    setQuickMessage(null);
    setIsOpen(false);
    scrollPanelToTop();
    } finally { saving.current = false; setIsSaving(false); }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!title.trim() || !dueAt || saving.current) return;
    saving.current = true; setIsSaving(true);
    try {
    const added = await addTask({
      title,
      dueAt: fromDateTimeLocalValue(dueAt),
      priority,
      notes,
      source: "manual"
    });
    if (!added) return;
    setTitle("");
    setNotes("");
    setPriority("medium");
    setIsOpen(false);
    scrollPanelToTop();
    } finally { saving.current = false; setIsSaving(false); }
  }

  return (
    <section className="panel-section">
      <button type="button" className="add-toggle" onClick={() => setIsOpen((value) => !value)}>
        <Plus aria-hidden="true" />
        <span>{ui.add.title}</span>
      </button>

      {isOpen ? (
        <div className="task-form">
          <div className="quick-add-row">
            <input
              value={quickInput}
              onChange={(event) => {
                setQuickInput(event.target.value);
                setQuickPreview(null);
                setQuickMessage(null);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  handleQuickParse();
                }
              }}
              placeholder={ui.add.quickPlaceholder}
            />
            <button type="button" className="primary-button" onClick={handleQuickParse}>
              {ui.add.quickParse}
            </button>
          </div>

          {quickPreview ? (
            <div className="quick-preview">
              <div>
                <p>{quickPreview.title}</p>
                <span>
                  {formatDue(quickPreview.dueAt, language)} · {priorityLabel[quickPreview.priority]}
                </span>
                {quickPreview.notes ? <p className="quick-preview-notes">{quickPreview.notes}</p> : null}
              </div>
              <button type="button" className="primary-button" disabled={isSaving} onClick={() => void handleQuickConfirm()}>
                {ui.add.quickConfirm}
              </button>
            </div>
          ) : null}
          {quickMessage ? <p className="setting-message">{quickMessage}</p> : null}

          <p className="section-label">{ui.add.manual}</p>
          <form className="task-form task-form--nested" onSubmit={(event) => void handleSubmit(event)}>
          <label>
            <span>{ui.task.title}</span>
            <input value={title} onChange={(event) => setTitle(event.target.value)} placeholder={ui.task.example} />
          </label>
          <label>
            <span>{ui.task.dueLabel}</span>
            <input type="datetime-local" value={dueAt} onChange={(event) => setDueAt(event.target.value)} />
          </label>
          <label>
            <span>{ui.task.priority}</span>
            <select value={priority} onChange={(event) => setPriority(event.target.value as TaskPriority)}>
              {priorityOptions.map((option) => (
                <option key={option} value={option}>
                  {option}
                </option>
              ))}
            </select>
          </label>
          <label><span>{ui.import.notes}</span><input value={notes} onChange={event => setNotes(event.target.value)}/></label>
          <button type="submit" className="primary-button" disabled={isSaving}>
            {ui.common.save}
          </button>
          </form>
        </div>
      ) : null}
    </section>
  );
}

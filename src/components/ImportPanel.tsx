import { JsonFileControls } from "../JsonFileControls";
import { useToolDisclosure } from "../ToolDisclosure";
import { useRef, useState } from "react";
import { parseCommand } from "../domain/commandParser";
import { fromDateTimeLocalValue, toDateTimeLocalValue } from "../domain/date";
import { type NewTaskInput, type TaskPriority } from "../domain/task";
import { useDeadlineStore } from "../store/deadlineStore";
import { getImportPrompt, getStrings } from "../i18n";
import { Copy, Plus, Trash2 } from "lucide-react";
import { priorityOptions, scrollPanelToTop } from "./panelUtils";

export interface ImportPreviewRow {
  id: string;
  lineNumber: number;
  ok: boolean;
  error?: string;
  title: string;
  dueAt: string;
  priority: TaskPriority;
  notes: string;
}

export function ImportPanel() {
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

export function emptyPreviewRow(lineNumber: number, error: string): ImportPreviewRow {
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

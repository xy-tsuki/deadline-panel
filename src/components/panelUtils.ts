// 面板组件共用的常量和 DOM 小工具。
import { type TaskPriority } from "../domain/task";

export const priorityOptions: TaskPriority[] = ["urgent", "high", "medium", "low"];

export function scrollPanelToTop() {
  const panel = document.querySelector(".expanded-panel, .settings-window");
  panel?.scrollTo({ top: 0, behavior: document.documentElement.dataset.lowPower === "true" ? "auto" : "smooth" });
}

export function nextAnimationFrame(): Promise<void> {
  return new Promise((resolve) => {
    window.requestAnimationFrame(() => resolve());
  });
}

export function isInteractiveTarget(target: EventTarget): boolean {
  return target instanceof Element && Boolean(target.closest("button,input,select,textarea,a"));
}

export function isTextEditingTarget(target: EventTarget): boolean {
  return target instanceof Element && Boolean(target.closest("input,select,textarea"));
}

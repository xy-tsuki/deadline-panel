// 截止时间相关的小工具：按天顺延、按剩余时间分色。
export function addDays(isoDate: string, days: number): string {
  const date = new Date(isoDate);
  const base = Number.isNaN(date.getTime()) ? new Date() : date;
  return new Date(base.getTime() + days * 24 * 60 * 60 * 1000).toISOString();
}

export function getDueTone(isoDate: string): "overdue" | "today" | "soon" | "normal" {
  const due = new Date(isoDate).getTime();
  if (Number.isNaN(due)) return "normal";

  const diff = due - Date.now();
  const oneDay = 24 * 60 * 60 * 1000;
  if (diff < 0) return "overdue";
  if (diff <= oneDay) return "today";
  if (diff <= oneDay * 3) return "soon";
  return "normal";
}

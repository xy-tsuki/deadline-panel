import { TopNSegments } from "../TopNSegments";
import { type FocusLimit, useDeadlineStore } from "../store/deadlineStore";
import { getStrings } from "../i18n";

export function FocusLimitControl({ selected }: { selected: FocusLimit }) {
  const setFocusLimit = useDeadlineStore((state) => state.setFocusLimit);
  const language = useDeadlineStore((state) => state.language);
  const ui = getStrings(language);

  return <TopNSegments value={selected} label={ui.focus.countLabel} onChange={setFocusLimit} />;
}

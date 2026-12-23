export { currentStage, GROUP_LABEL, GROUP_ORDER, GROUP_TONE, headline, knots, STAGE_LABEL, statusOf, threadLabel } from "./stage";
export { StageBar } from "./StageBar";
export { isThin, needOf, type Need, type NeedTab } from "./needs";
export { isUnread, useInbox } from "./inbox";
export { runEndOf, runEndOfStage, runEndText, runEndTone, workFailed, type RunEndForm } from "./runEnd";
export { CriteriaList } from "./CriteriaList";
export { doneWhenOf, reportedBy } from "./doneWhen";
export { GateCard } from "./GateCard";
export { movePin, togglePin, usePins } from "./pins";

/** Design options the agent drew (threadline/designs/…): committed with the feature, not counted as built changes. */
export const isDesignDraft = (path: string) => path.startsWith("threadline/designs/");
export { isBlocked, rowsOf, sortRows, waitsOnYou, workCounts, type WorkCounts, type WorkRow } from "./rows";

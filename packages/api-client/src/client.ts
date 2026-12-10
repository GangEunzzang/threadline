import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DaemonEvent } from "./generated/DaemonEvent";
import type { Capture } from "./generated/Capture";
import type { CrashList } from "./generated/CrashList";
import type { FeatureId } from "./generated/FeatureId";
import type { DaemonInfo } from "./generated/DaemonInfo";
import type { DesignSystemView } from "./generated/DesignSystemView";
import type { DesignVariant } from "./generated/DesignVariant";
import type { DocHit } from "./generated/DocHit";
import type { DocsView } from "./generated/DocsView";
import type { Detection } from "./generated/Detection";
import type { UsageReport } from "./generated/UsageReport";
import type { Event } from "./generated/Event";
import type { FeatureView } from "./generated/FeatureView";
import type { PresetInfo } from "./generated/PresetInfo";
import type { FeatureMap } from "./generated/FeatureMap";
import type { MapView } from "./generated/MapView";
import type { MapRun } from "./generated/MapRun";
import type { RunComparison } from "./generated/RunComparison";
import type { QueueView } from "./generated/QueueView";
import type { FeatureScreens } from "./generated/FeatureScreens";
import type { Prototype } from "./generated/Prototype";
import type { Starter } from "./generated/Starter";
import type { StarterWritten } from "./generated/StarterWritten";
import type { Issue } from "./generated/Issue";
import type { TrackerStatus } from "./generated/TrackerStatus";
import type { RunRecord } from "./generated/RunRecord";
import type { WorktreeInfo } from "./generated/WorktreeInfo";
import type { PrDraft } from "./generated/PrDraft";
import type { PrStatus } from "./generated/PrStatus";
import type { PrThreads } from "./generated/PrThreads";
import type { StackEntry } from "./generated/StackEntry";
import type { HostStatus } from "./generated/HostStatus";
import type { PreviewView } from "./generated/PreviewView";
import type { ProcessView } from "./generated/ProcessView";
import type { RepoInfo } from "./generated/RepoInfo";
import type { SampleCreated } from "./generated/SampleCreated";
import type { SetupReport } from "./generated/SetupReport";
import type { ScreenView } from "./generated/ScreenView";
import type { ShipOptions } from "./generated/ShipOptions";
import type { Request } from "./generated/Request";
import type { NoteDraft } from "./generated/NoteDraft";
import type { ReleasesView } from "./generated/ReleasesView";
import type { RewindPreview } from "./generated/RewindPreview";
import type { SessionRow } from "./generated/SessionRow";
import type { Transcript } from "./generated/Transcript";
import type { ModelsView } from "./generated/ModelsView";
import type { SavedPrompt } from "./generated/SavedPrompt";
import type { TermAttached } from "./generated/TermAttached";
import type { TermLayout } from "./generated/TermLayout";
import type { BranchList } from "./generated/BranchList";
import type { BranchStatus } from "./generated/BranchStatus";
import type { BranchUpdate } from "./generated/BranchUpdate";
import type { MachineView } from "./generated/MachineView";
import type { OpenApp } from "./generated/OpenApp";
import type { AgentToolsView } from "./generated/AgentToolsView";
import type { AskAnswer } from "./generated/AskAnswer";
import type { CliStatus } from "./generated/CliStatus";
import type { TermText } from "./generated/TermText";
import type { WorkersView } from "./generated/WorkersView";
import type { AccountsView } from "./generated/AccountsView";
import type { AccountSignIn } from "./generated/AccountSignIn";
import type { AccountPane } from "./generated/AccountPane";
import type { FileContent } from "./generated/FileContent";
import type { FileDir } from "./generated/FileDir";
import type { FileHit } from "./generated/FileHit";
import type { FileWrite } from "./generated/FileWrite";
import type { FileTrashed } from "./generated/FileTrashed";
import type { ChangeKind } from "./generated/ChangeKind";
import type { CommitStatus } from "./generated/CommitStatus";
import type { FileChange } from "./generated/FileChange";
import type { ReviewPoint } from "./generated/ReviewPoint";

type Results = {
  "daemon.info": DaemonInfo;
  "daemon.shutdown": null;
  "repo.open": RepoInfo;
  "repo.recent": RepoInfo[];
  "repo.setup": SetupReport;
  "config.save": SetupReport;
  "sample.create": SampleCreated;
  "agents.detect": Detection[];
  "agents.usage": UsageReport[];
  "accounts.list": AccountsView;
  "accounts.add": AccountSignIn;
  "accounts.sign_in": AccountSignIn;
  "accounts.pane": AccountPane;
  "accounts.pane_write": null;
  "accounts.pane_resize": null;
  "accounts.pane_close": null;
  "accounts.remove": AccountsView;
  "accounts.order": AccountsView;
  "accounts.default": AccountsView;
  "accounts.prefs": AccountsView;
  "feature.account": FeatureView;
  "features.list": FeatureView[];
  "feature.get": FeatureView;
  "feature.thread": Event[];
  "feature.create": FeatureView;
  "spec.edit": FeatureView;
  "spec.approve": FeatureView;
  "spec.review": FeatureView;
  "spec.answer": FeatureView;
  "spec.verify": FeatureView;
  "spec.ask": FeatureView;
  "spec.add": FeatureView;
  "message.send": FeatureView;
  "message.cancel": FeatureView;
  "message.send_queued": FeatureView;
  "message.edit_queued": FeatureView;
  "message.reorder_queued": FeatureView;
  "models.list": ModelsView;
  "models.set_default": ModelsView;
  "attach.paste": string;
  "term.run": ProcessView;
  "ship.draft": PrDraft;
  "design.import": FeatureView;
  "design.reopen": FeatureView;
  "settings.locale": null;
  "machine.get": MachineView;
  "machine.set": MachineView;
  "open.apps": OpenApp[];
  "open.in": string;
  "agents.tools": AgentToolsView;
  "tools.allow": FeatureView;
  "tools.remember": string[];
  "tools.forget": string[];
  "map.get": MapView;
  "map.draft": FeatureMap;
  "map.save": MapView;
  "map.run": MapView;
  "map.runs": MapRun[];
  "map.run_file": string;
  "map.send_back": FeatureView;
  "map.compare": RunComparison;
  "map.cancel": QueueView;
  "qa.screens": FeatureScreens;
  "qa.run_screens": FeatureScreens;
  "map.prototype": Prototype;
  "map.prototype_export": string;
  "setup.starters": Starter[];
  "setup.write_starter": StarterWritten;
  "issues.trackers": TrackerStatus[];
  "issues.list": Issue[];
  "issues.connect": TrackerStatus[];
  "feature.from_issue": FeatureView;
  "worktrees.list": WorktreeInfo[];
  "worktrees.keep": null;
  "worktrees.remove": null;
  "runs.list": RunRecord[];
  "repo.clone": RepoInfo;
  "pr.status": PrStatus;
  "pr.feedback": FeatureView;
  "pr.merge": PrStatus;
  "pr.auto_off": PrStatus;
  "pr.ready": PrStatus;
  "pr.threads": PrThreads;
  "pr.reply": PrThreads;
  "pr.resolve": PrThreads;
  "pr.react": PrThreads;
  "pr.thread_to_agent": FeatureView;
  "pr.draft_reply": FeatureView;
  "pr.draft_reply_stop": FeatureView;
  "feature.stack": StackEntry[];
  "hosts.list": HostStatus[];
  "hosts.connect": HostStatus[];
  "branches.list": BranchList;
  "branch.status": BranchStatus | null;
  "branch.update": BranchUpdate;
  "branch.send_conflicts": FeatureView;
  "term.open": null;
  "term.layout": TermLayout;
  "term.save": TermLayout;
  "term.attach": TermAttached;
  "term.write": null;
  "term.resize": null;
  "process.get": ProcessView | null;
  "process.stop": null;
  "preview.get": PreviewView;
  "preview.start": PreviewView;
  "feature.diff": string;
  "feature.kinds": Record<string, ChangeKind>;
  "feature.image": string | null;
  "review.point": ReviewPoint | null;
  "review.mark": ReviewPoint;
  "review.files": FileChange[];
  "commit.status": CommitStatus;
  "commit.diff": string;
  "commit.stage": CommitStatus;
  "commit.unstage": CommitStatus;
  "commit.part": CommitStatus;
  "commit.draft": string;
  "commit.create": CommitStatus;
  "keys.get": Record<string, string | null>;
  "keys.set": Record<string, string | null>;
  "checks.suggest": string | null;
  "checks.run": FeatureView;
  "qa.verify": FeatureView;
  "ship.options": ShipOptions;
  "ship.run": FeatureView;
  "design.start": FeatureView;
  "design.variants": DesignVariant[];
  "design.file": string;
  "design.approve": FeatureView;
  "design.skip": FeatureView;
  "designs.library": ScreenView[];
  "designs.capture": Capture;
  "design.capture": Capture;
  "designs.sign_in": null;
  "designs.last_capture": Capture | null;
  "ds.get": DesignSystemView;
  "ds.presets": PresetInfo[];
  "ds.fork": DesignSystemView;
  "ds.save": DesignSystemView;
  "ds.import": DesignSystemView;
  "ds.fix": FeatureView;
  "run.stop": null;
  "run.cancel_resume": FeatureView;
  "design.pin_add": FeatureView;
  "design.pin_resolve": FeatureView;
  "design.pins_send": FeatureView;
  "preview.pick_shot": string;
  "preview.save_pick": string;
  "docs.get": DocsView;
  "docs.read": string;
  "docs.image": string;
  "docs.search": DocHit[];
  "docs.draft": DocsView;
  "docs.stop": DocsView;
  "docs.accept": FeatureView;
  "docs.dismiss": DocsView;
  "docs.restore": DocsView;
  "releases.get": ReleasesView;
  "release.draft": NoteDraft;
  "release.start": ReleasesView;
  "release.preview": ReleasesView;
  "release.promote": ReleasesView;
  "release.cancel": ReleasesView;
  "release.rollback": ReleasesView;
  "release.note": ReleasesView;
  "pins.list": FeatureId[];
  "prompts.list": SavedPrompt[];
  "prompts.save": SavedPrompt[];
  "prompts.remove": SavedPrompt[];
  "pins.set": FeatureId[];
  "files.list": FileDir;
  "files.read": FileContent;
  "files.write": FileWrite;
  "files.search": FileHit[];
  "files.create": null;
  "files.rename": null;
  "files.delete": FileTrashed;
  "files.restore": string;
  "files.base": FileContent | null;
  "files.trashed": FileTrashed[];
  "files.import": string[];
  "crash.list": CrashList;
  "crash.delete": null;
  "worker.start": FeatureView;
  "workers.get": WorkersView;
  "worker.ask": AskAnswer;
  "worker.reply": FeatureView;
  "lead.note": null;
  "workers.stop": number;
  "term.new": string;
  "term.read": TermText;
  "cli.status": CliStatus;
  "cli.install": CliStatus;
  "cli.uninstall": CliStatus;
  "session.rewind_preview": RewindPreview;
  "session.rewind": FeatureView;
  "session.undo_rewind": FeatureView;
  "session.fork": FeatureView;
  "task.stop": null;
  "sessions.list": SessionRow[];
  "sessions.get": Transcript;
  "sessions.adopt": FeatureView;
};

export type Method = Request["method"];
type ParamsOf<M extends Method> = Extract<Request, { method: M }> extends { params: infer P } ? P : undefined;

export class RpcError extends Error {}

export async function call<M extends Method>(
  method: M,
  ...params: ParamsOf<M> extends undefined ? [] : [ParamsOf<M>]
): Promise<Results[M]> {
  try {
    return await invoke<Results[M]>("rpc", { method, params: params[0] ?? null });
  } catch (e) {
    throw new RpcError(typeof e === "string" ? e : e instanceof Error ? e.message : "Something went wrong.");
  }
}

export function onDaemonEvent(handler: (event: DaemonEvent) => void): Promise<UnlistenFn> {
  return listen<DaemonEvent>("daemon://event", (e) => handler(e.payload));
}

export function onDaemonStatus(handler: (status: { connected: boolean; failed?: boolean }) => void): Promise<UnlistenFn> {
  return listen<{ connected: boolean; failed?: boolean }>("daemon://status", (e) => handler(e.payload));
}

/** Written straight to this Mac's crash folder by the app shell, so it works while the daemon is down. */
export function recordCrash(message: string, details: string): Promise<void> {
  return invoke<void>("record_crash", { kind: "error", message, details }).catch(() => undefined);
}

/** Tells the app shell's freeze watchdog the window is alive; `awake` is false while the window is hidden. */
export function heartbeat(awake: boolean, screen: string, first: boolean): Promise<void> {
  return invoke<void>("heartbeat", { awake, screen, first }).catch(() => undefined);
}

export function daemonConnected(): Promise<boolean> {
  return invoke<boolean>("daemon_connected").catch(() => false);
}

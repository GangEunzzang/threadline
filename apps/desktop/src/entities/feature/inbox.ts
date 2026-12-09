import type { FeatureView } from "@threadline/api-client";
import { create } from "zustand";
import type { Need } from "./needs";

const KEY = "threadline.inbox.read";

type Reads = Record<string, string>;

function load(): Reads {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Reads;
  } catch {
    return {};
  }
}

function save(reads: Reads) {
  try {
    localStorage.setItem(KEY, JSON.stringify(reads));
  } catch {
    return;
  }
}

const slot = (repo: string, id: string) => `${repo}#${id}`;

/** Changes when the feature waits on you for something new, so a new need shows as unread again. */
export const needKey = (f: FeatureView, need: Need) => `${need.kind}|${need.text}|${f.asked?.at_ms ?? ""}`;

type Inbox = {
  reads: Reads;
  markRead: (repo: string, f: FeatureView, need: Need) => void;
  markUnread: (repo: string, id: string) => void;
};

export const useInbox = create<Inbox>((set, get) => ({
  reads: load(),
  markRead: (repo, f, need) => {
    const key = needKey(f, need);
    if (get().reads[slot(repo, f.id)] === key) return;
    const reads = { ...get().reads, [slot(repo, f.id)]: key };
    save(reads);
    set({ reads });
  },
  markUnread: (repo, id) => {
    const reads = { ...get().reads };
    delete reads[slot(repo, id)];
    save(reads);
    set({ reads });
  },
}));

export const isUnread = (reads: Reads, repo: string, f: FeatureView, need: Need) => reads[slot(repo, f.id)] !== needKey(f, need);

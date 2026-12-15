import styles from "./Icon.module.css";

const paths = {
  features: "M3 4h10M3 8h10M3 12h6",
  plus: "M8 3v10M3 8h10",
  minus: "M4 8h8",
  search: "M7 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM10 10l3 3",
  branch: "M5 2.5v5M5 10.5v3M11 7.5c0 2-3 2-6 3M5 4a1.5 1.5 0 1 0 0-3M11 6a1.5 1.5 0 1 0 0-3",
  folder: "M2.5 4.5h4l1.5 1.5h5.5v6.5h-11z",
  check: "M3.5 8.5l3 3 6-7",
  x: "M4.5 4.5l7 7M11.5 4.5l-7 7",
  send: "M3 8h9M8.5 4.5 12 8l-3.5 3.5",
  stop: "M4.5 4.5h7v7h-7z",
  chev: "M6 4l4 4-4 4",
  down: "M4 6l4 4 4-4",
  docs: "M4 2.5h5.5L12 5v8.5H4zM6 8h4M6 10.5h4",
  agents: "M3 4.5h10v8H3zM8 2v2.5M6 8.5h.01M10 8.5h.01",
  back: "M10 4L6 8l4 4",
  image: "M2.5 3h11v10h-11zM3 12l3.5-3.5 2.5 2.5 2-2 2.5 2.5M6 6.5h.01",
  release: "M8 11V3M4.5 6.5 8 3l3.5 3.5M3 13.5h10",
  pin: "M6 2.5h4M7 2.5v4L4.5 9.5h7L9 6.5v-4M8 9.5v4",
  trash: "M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.5 8.5h6l.5-8.5",
  bookmark: "M4.5 2.5h7v11L8 10.5l-3.5 3z",
  edit: "M10.5 3l2.5 2.5L6 12.5H3.5V10z",
  up: "M4 10l4-4 4 4",
  terminal: "M2.5 3h11v10h-11zM5 6.5 7 8l-2 1.5M8.5 10h2.5",
  splitRight: "M2.5 3h11v10h-11zM8 3v10",
  splitDown: "M2.5 3h11v10h-11zM2.5 8h11",
  sun: "M8 5.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM8 1.5V3M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1 1M11.6 11.6l1 1M3.4 12.6l1-1M11.6 4.4l1-1",
  lock: "M4.5 7.5h7v6h-7zM6 7.5v-2a2 2 0 0 1 4 0v2",
  cloud: "M4.5 12.5h7a2.5 2.5 0 0 0 .3-5A3.5 3.5 0 0 0 5 6.6a3 3 0 0 0-.5 5.9z",
  pointer: "M4 2.5l8 5.5-3.5.8 2 3.7-1.6.8-2-3.7L4.5 12z",
  reload: "M12.5 8a4.5 4.5 0 1 1-1.3-3.2M12.5 2.5v2.8H9.7",
  rotate: "M3.5 5.5h6v8h-6zM10.5 2.5a3 3 0 0 1 3 3M13.5 5.5l-1.2-.6M13.5 5.5l.6-1.2",
  unlock: "M4.5 7.5h7v6h-7zM6 7.5v-2a2 2 0 0 1 3.9-.6",
  clock: "M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 5v3l2 1.5",
  calendar: "M2.5 3.5h11v10h-11zM2.5 6.5h11M5.5 2v3M10.5 2v3",
  play: "M5 3.5v9l7-4.5z",
  stack: "M8 2.5 13.5 5 8 7.5 2.5 5zM2.5 8 8 10.5 13.5 8M2.5 11 8 13.5 13.5 11",
  comment: "M2.5 3.5h11v7.5H7l-3 2.5V11H2.5z",
  reply: "M6.5 4.5 3 8l3.5 3.5M3 8h6.5a3.5 3.5 0 0 1 3.5 3.5",
  thumbsUp: "M5 7.5v6H2.5v-6zM5 7.5l2.5-5a1.5 1.5 0 0 1 2 1.4V6.5h3.1a1 1 0 0 1 1 1.2l-1 4.6a1.5 1.5 0 0 1-1.5 1.2H5",
  thumbsDown: "M5 8.5v-6H2.5v6zM5 8.5l2.5 5a1.5 1.5 0 0 0 2-1.4V9.5h3.1a1 1 0 0 0 1-1.2l-1-4.6a1.5 1.5 0 0 0-1.5-1.2H5",
  heart: "M8 13.5S2.5 10 2.5 6.3A2.8 2.8 0 0 1 8 5a2.8 2.8 0 0 1 5.5 1.3C13.5 10 8 13.5 8 13.5z",
  hooray: "M2.5 13.5 5.5 5l5.5 5.5zM9.5 2.5v1.5M12 6.5h1.5M11 4.5l1.5-1.5M4 10l2 2",
  rocket: "M13.5 2.5c-4 0-6.5 2.5-8 6.5l1.5 1.5c4-1.5 6.5-4 6.5-8zM5.5 9H3l1.5-2.5H7M7 10.5V13l2.5-1.5V9M10.5 5.5h.01",
  eyes: "M1.5 8s2.5-4.5 6.5-4.5S14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM8 9.8a1.8 1.8 0 1 0 0-3.6 1.8 1.8 0 0 0 0 3.6z",
  mic: "M6 3.5a2 2 0 0 1 4 0v4a2 2 0 0 1-4 0zM4 7.5a4 4 0 0 0 8 0M8 11.5v2.5",
  gauge: "M2.5 11a5.5 5.5 0 1 1 11 0M8 11l2.5-3",
  inbox: "M2.5 9.5h3l1 2h3l1-2h3M2.5 9.5 4 3.5h8l1.5 6v3h-11z",
  globe: "M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM2.5 8h11M8 2.5c1.5 1.6 2.2 3.4 2.2 5.5S9.5 11.9 8 13.5C6.5 11.9 5.8 10.1 5.8 8S6.5 4.1 8 2.5z",
  files: "M5.5 2.5h4l2.5 2.5v6H5.5zM9.5 2.5V5H12M3.5 5v8.5H10",
  more: "M3.2 8a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0zM7.2 8a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0zM11.2 8a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0z",
  bell: "M4 11V7.5a4 4 0 0 1 8 0V11l1 1.5H3zM6.6 13.5a1.5 1.5 0 0 0 2.8 0",
  bellOff: "M4 11V7.5c0-.6.1-1.1.3-1.6M6 4a4 4 0 0 1 6 3.5V11l1 1.5H5M6.6 13.5a1.5 1.5 0 0 0 2.8 0M2.5 2.5l11 11",
  keyboard:"M2 4.5h12v7H2zM4.5 7h.01M7 7h.01M9.5 7h.01M12 7h.01M5 9.5h6",
  help: "M8 14a6 6 0 1 0 0-12 6 6 0 0 0 0 12zM6.3 6.2a1.8 1.8 0 0 1 3.5.6c0 1.2-1.8 1.5-1.8 2.6M8 11.3h.01",
  expand: "M2.5 6V2.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10",
  collapse: "M6 2.5V6H2.5M13.5 6H10V2.5M10 13.5V10h3.5M2.5 10H6v3.5",
  popOut: "M9.5 2.5h4v4M13.5 2.5 8 8M11.5 9.5v4h-9v-9h4",
  settings: "M8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM8 2v1.6M8 12.4V14M2 8h1.6M12.4 8H14M3.8 3.8l1.1 1.1M11.1 11.1l1.1 1.1M3.8 12.2l1.1-1.1M11.1 4.9l1.1-1.1",
} as const;

export type IconName = keyof typeof paths;

export function Icon({ name, size = 16, color = "currentColor" }: { name: IconName; size?: number; color?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke={color} strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={styles.icon}>
      <path d={paths[name]} />
    </svg>
  );
}

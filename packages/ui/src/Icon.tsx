const paths = {
  features: "M3 4h10M3 8h10M3 12h6",
  plus: "M8 3v10M3 8h10",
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
  inbox: "M2.5 9.5h3l1 2h3l1-2h3M2.5 9.5 4 3.5h8l1.5 6v3h-11z",
  settings: "M8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM8 2v1.6M8 12.4V14M2 8h1.6M12.4 8H14M3.8 3.8l1.1 1.1M11.1 11.1l1.1 1.1M3.8 12.2l1.1-1.1M11.1 4.9l1.1-1.1",
} as const;

export type IconName = keyof typeof paths;

export function Icon({ name, size = 16, color = "currentColor" }: { name: IconName; size?: number; color?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke={color} strokeWidth={1.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ flex: "none" }}>
      <path d={paths[name]} />
    </svg>
  );
}

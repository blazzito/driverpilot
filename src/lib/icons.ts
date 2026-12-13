// Íconos de línea (24×24, trazo de 2 px), del mismo juego que Mixer. Solo
// trazados: nunca se insertan como HTML.

function gearPath(): string {
  const points: string[] = [];
  for (let i = 0; i < 32; i++) {
    const angle = (i / 32) * Math.PI * 2 - Math.PI / 2;
    const radius = i % 4 < 2 ? 10 : 7.6;
    points.push(`${(12 + radius * Math.cos(angle)).toFixed(2)} ${(12 + radius * Math.sin(angle)).toFixed(2)}`);
  }
  return `M${points.join("L")}z`;
}

export const ICONS = {
  chip: [
    "M7 9a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2z",
    "M10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4",
  ],
  monitor: ["M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z", "M8 21h8M12 16v5"],
  network: ["M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6z", "M12 8v4M6 16v-4h12v4"],
  speaker: ["M11 5 6 9H3v6h3l5 4z", "M15.5 8.5a5 5 0 0 1 0 7", "M18.5 5.5a9 9 0 0 1 0 13"],
  disk: ["M5 4h14l2 9v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-5z", "M3 13h18", "M7 16.5h.01M11 16.5h.01"],
  usb: ["M12 19V4M9.5 6.5 12 3l2.5 3.5", "M12 16 7 13v-3M12 13l5-3V7.5", "M13.5 20a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0z", "M6 8.5h2v2H6zM16 5.5h2v2h-2z"],
  bluetooth: ["M7 7.5l10 9L12 21V3l5 4.5-10 9"],
  keyboard: ["M2 8a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2z", "M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"],
  app: ["M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z"],
  scan: ["M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2", "M4 12h16"],
  history: ["M4 12a8 8 0 1 0 2.5-5.8L4 8.5", "M4 4v4.5h4.5", "M12 8v4.5l3 2"],
  block: ["M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z", "M5.7 5.7l12.6 12.6"],
  gear: [gearPath(), "M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z"],
  download: ["M12 4v11M7 10l5 5 5-5", "M5 20h14"],
  shield: ["M12 3l8 3v6c0 4.5-3.3 7.8-8 9-4.7-1.2-8-4.5-8-9V6z", "M8.5 12l2.5 2.5 4.5-5"],
  archive: ["M3 4h18v5H3z", "M5 9v11h14V9M10 13h4"],
  check: ["M5 12.5l4.5 4.5L19 7"],
  pause: ["M9 5v14M15 5v14"],
  search: ["M18 11a7 7 0 1 1-14 0 7 7 0 0 1 14 0z", "M16 16l5 5"],
  chevron: ["M9 6l6 6-6 6"],
  warning: ["M12 3 22 20H2z", "M12 10v4M12 17h.01"],
  close: ["M6 6l12 12M18 6 6 18"],
  minimize: ["M6 12h12"],
  maximize: ["M6.5 6.5h11v11h-11z"],
  restore: ["M8.5 9.5h9v9h-9z", "M6.5 15.5V6.5h9"],
} as const satisfies Record<string, readonly string[]>;

export type IconName = keyof typeof ICONS;

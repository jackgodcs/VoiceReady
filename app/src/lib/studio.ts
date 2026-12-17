import { call, type Channel } from "./api";

export type Speaker = "mic" | "system" | "file";
export type Line = { id: number; session: number; start: number; end: number; speaker: Speaker; text: string };
export type Session = { id: number; title: string; duration: number; source: string };
export type Devices = { outputs: { id: string; name: string }[]; apps: [number,string][]; sessions: number[]; process: boolean };
export type Track = { speaker: Speaker; path: string };
export const labels = { mic: "我", system: "电脑声音", file: "文件" };
export const studio = <Result = void>(action: string, args: unknown = {}) => call<Result>("studio", { action, args });
export const records = <Result = void>(action: string, args: unknown = {}) => call<Result>("records", { action, args });
export const clock = (ms: number) => [Math.floor(ms / 3600000), Math.floor(ms / 60000) % 60, Math.floor(ms / 1000) % 60].map(value => String(value).padStart(2,"0")).join(":");
export const preferences = {
  source: "mic", output: "", channel: "doubao" as Channel, fileChannel: "doubao" as Channel,
  privacy: "mic", saveAudio: false, silence: 700, maxSeconds: 20, maxChars: 80, days: 0,
  separator: "newline", punctuation: true, times: true, speakers: true, font: 24, opacity: 78, lines: 2, through: false,
  background: "#0c0d17", foreground: "#ffffff", hideSeconds: 2,
};

export function captionBackground(options: typeof preferences) {
  return options.background + Math.round(options.opacity * 255 / 100).toString(16).padStart(2, "0");
}

export function liveCaptions(options: typeof preferences, display: (rows: Line[]) => void) {
  let rows: Line[] = [];
  let timer: ReturnType<typeof setTimeout>;
  function clear() {
    clearTimeout(timer);
    rows = [];
    display(rows);
  }
  return { clear, push(line: Line) {
    if (!line.text.trim()) return;
    const previous = rows.find(item => item.speaker === line.speaker && item.start === line.start);
    if (previous?.text === line.text) return;
    rows = timeline(rows.filter(item => item !== previous), [line]).slice(-6);
    display(rows);
    clearTimeout(timer);
    timer = setTimeout(clear, options.hideSeconds * 1000);
  } };
}

export function timeline(rows: Line[], drafts: Line[]) {
  return [...rows,...drafts].sort((left,right) => left.start - right.start || left.id - right.id);
}

export function updateDraft(drafts: Line[], line: Line) {
  const other = drafts.filter(item => item.speaker !== line.speaker || item.start !== line.start);
  return line.text ? [...other,line] : other;
}

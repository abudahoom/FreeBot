export const names = {
  idle: "Idle",
  thinking: "Thinking",
  working: "Working",
  approval: "Needs approval",
  done: "Done",
  error: "Error",
  rate_limited: "Rate limited",
} as const;
export type Mood = keyof typeof names;
export const moods = Object.keys(names) as Mood[];
const priority: Mood[] = [
  "rate_limited",
  "error",
  "approval",
  "working",
  "thinking",
  "done",
];
export function moodFor(flags: Partial<Record<Mood, boolean>>): Mood {
  return priority.find((m) => flags[m]) ?? "idle";
}
export const action = {
  idle: "Ready for a message",
  thinking: "Thinking about your request",
  working: "Working on your task",
  approval: "Waiting for your approval",
  done: "Task complete",
  error: "Something went wrong",
  rate_limited: "Waiting for the limit to reset",
};

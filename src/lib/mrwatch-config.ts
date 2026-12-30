// Kept apart from mrwatch.svelte.ts so state.svelte.ts can use the defaults without an import cycle.

/** Things that can put a dot on an MR. */
export const MR_EVENTS = ['approved', 'changes', 'comment', 'review', 'pipelineFailed', 'closed', 'pipelinePassed', 'conflicts', 'commits'] as const;
export type MrEvent = (typeof MR_EVENTS)[number];

export const DEFAULT_EVENTS: Record<MrEvent, boolean> = {
  approved: true,
  changes: true,
  comment: true,
  review: true,
  pipelineFailed: true,
  closed: true,
  pipelinePassed: false,
  conflicts: false,
  commits: false,
};

export interface MrWatchConfig {
  enabled: boolean;
  minutes: number;
  events: Record<MrEvent, boolean>;
  /** MR keys that never get a dot. */
  muted: string[];
}

export function defaultMrWatch(): MrWatchConfig {
  return { enabled: true, minutes: 2, events: { ...DEFAULT_EVENTS }, muted: [] };
}

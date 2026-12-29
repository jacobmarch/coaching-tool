// Back navigation for links between records. Pure, so the rules are tested without rendering.
// The stack holds the tab the coach was on before each link was followed, most recent last.

const MAX_DEPTH = 20;

/** Records the current tab before a link opens another one. */
export function pushBack(stack: string[], from: string | null): string[] {
  if (!from) return stack;
  // Following a link back to the same tab should not stack duplicates.
  const next = stack[stack.length - 1] === from ? stack : [...stack, from];
  return next.slice(-MAX_DEPTH);
}

/** Removes the most recent entry. Returns the tab to go back to, or null when there is none. */
export function popBack(stack: string[]): { stack: string[]; target: string | null } {
  if (stack.length === 0) return { stack, target: null };
  return { stack: stack.slice(0, -1), target: stack[stack.length - 1] ?? null };
}

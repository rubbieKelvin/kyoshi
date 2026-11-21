import type { Task, TodoList } from "../shared/types";

export const UPCOMING = 2;

export interface ViewOptions {
  /** `!todo` expanded view: every task, completed ones included. */
  expanded: boolean;
  /** `?mode=full`: always list every pending task instead of the compact view. */
  full: boolean;
  /** Tasks just ticked off, kept on screen briefly so the tick can animate. */
  lingering: ReadonlySet<number>;
}

export interface View {
  items: Task[];
  /** Pending tasks not shown in the compact view. */
  more: number;
}

export function selectItems(todo: TodoList, o: ViewOptions): View {
  const pending = todo.tasks.filter((t) => !t.done);
  if (o.expanded) return { items: todo.tasks, more: 0 };
  if (o.full) return { items: todo.tasks.filter((t) => !t.done || o.lingering.has(t.id)), more: 0 };

  // Compact: the active task plus the next few, in list order.
  const active = pending.find((t) => t.id === todo.active);
  const upcoming = pending.filter((t) => t !== active).slice(0, UPCOMING);
  const shown = new Set([...(active ? [active.id] : []), ...upcoming.map((t) => t.id)]);
  return {
    items: todo.tasks.filter((t) => shown.has(t.id) || o.lingering.has(t.id)),
    more: pending.length - shown.size,
  };
}

/** Ids that were pending in `prev` and are done now. Tasks unseen before (e.g. a first snapshot) don't count. */
export function newlyDone(prev: ReadonlyMap<number, boolean>, tasks: Task[]): number[] {
  return tasks.filter((t) => t.done && prev.get(t.id) === false).map((t) => t.id);
}

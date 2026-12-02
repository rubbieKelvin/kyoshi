import { describe, expect, it } from "vitest";
import type { Task, TodoList } from "../shared/types";
import { newlyDone, selectItems } from "./view";

const task = (id: number, done = false): Task => ({ id, title: `t${id}`, done });
const list = (tasks: Task[], active: number | null): TodoList => ({ tasks, active });
const none = new Set<number>();
const ids = (items: Task[]) => items.map((t) => t.id);

describe("selectItems", () => {
  const todo = list([task(1, true), task(2), task(3), task(4), task(5), task(6)], 3);

  it("compact shows the active task and the next two pending, with a count of the rest", () => {
    const v = selectItems(todo, { expanded: false, full: false, lingering: none });
    expect(ids(v.items)).toEqual([2, 3, 4]);
    expect(v.more).toBe(2);
  });

  it("compact keeps a just-completed task on screen while it lingers", () => {
    const v = selectItems(todo, { expanded: false, full: false, lingering: new Set([1]) });
    expect(ids(v.items)).toEqual([1, 2, 3, 4]);
  });

  it("full lists every pending task and hides completed ones unless lingering", () => {
    expect(ids(selectItems(todo, { expanded: false, full: true, lingering: none }).items)).toEqual([2, 3, 4, 5, 6]);
    expect(ids(selectItems(todo, { expanded: false, full: true, lingering: new Set([1]) }).items)).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it("expanded lists everything including completed tasks", () => {
    const v = selectItems(todo, { expanded: true, full: false, lingering: none });
    expect(ids(v.items)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(v.more).toBe(0);
  });

  it("copes with no active task and an empty list", () => {
    expect(ids(selectItems(list([task(1), task(2), task(3), task(4)], null), { expanded: false, full: false, lingering: none }).items)).toEqual([1, 2]);
    expect(selectItems(list([], null), { expanded: false, full: false, lingering: none })).toEqual({ items: [], more: 0 });
  });
});

describe("newlyDone", () => {
  it("reports only tasks that flipped from pending to done", () => {
    const prev = new Map([[1, false], [2, true], [3, false]]);
    expect(newlyDone(prev, [task(1, true), task(2, true), task(3), task(4, true)])).toEqual([1]);
  });
});

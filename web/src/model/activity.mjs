import { namedOperation, operation, taskTitle } from "#model/operation";

export const activityLimit = 15;

// A command may finish through both its broadcast and the caller's reply.
export function recordActivity(items, job, now) {
  if (!job?.complete) return items;
  const previous = items.find((item) => item.id === job.id);
  return [
    { ...job, finishedAt: previous?.finishedAt ?? now },
    ...items.filter((item) => item.id !== job.id),
  ].slice(0, activityLimit);
}

export function activityItems(activity, live = [], data) {
  const titles = Object.fromEntries(
    (data?.services ?? [])
      .filter((row) => row.title)
      .map((row) => [row.name, row.title]),
  );
  return activity.map((entry) => {
    const current = live.find((row) => row.id === entry.id);

    const item = operation(entry);
    item.title.name = taskTitle(item, data) ?? item.task;
    const summary = namedOperation(
      { ...item, complete: true, restored: true },
      titles,
    );
    return current
      ? { ...current, title: summary.title, finishedAt: entry.finishedAt }
      : summary;
  });
}

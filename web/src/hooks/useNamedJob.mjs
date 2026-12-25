import { useMemo } from "react";

import { namedOperation, taskTitle } from "#model/operation";

export function useNamedJob(job, data) {
  const taskName = taskTitle(job, data);
  const titles = JSON.stringify(
    Object.fromEntries(
      (data?.services || [])
        .filter((s) => s.title)
        .map((s) => [s.name, s.title]),
    ),
  );
  return useMemo(
    () =>
      namedOperation(
        taskName && !job.title.name
          ? { ...job, title: { ...job.title, name: taskName } }
          : job,
        JSON.parse(titles),
      ),
    [job, taskName, titles],
  );
}

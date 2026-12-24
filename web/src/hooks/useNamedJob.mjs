import { useMemo } from "react";

import { namedOperation } from "#model/operation";

export function useNamedJob(job, data) {
  // A resumed operation can arrive before the first workspace snapshot.
  const taskName =
    job?.action === "action" && job.task && data?.profile === job.profile
      ? data.services
          .find((s) => s.name === job.names[0])
          ?.actions?.find((task) => task.id === job.task)?.name
      : null;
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

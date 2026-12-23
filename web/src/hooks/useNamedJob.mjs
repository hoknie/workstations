import { useMemo } from "react";

export function useNamedJob(job, data) {
  // A resumed operation can arrive before the first workspace snapshot.
  const taskName =
    job?.action === "action" && job.task && data?.profile === job.profile
      ? data.services
          .find((s) => s.name === job.names[0])
          ?.actions?.find((task) => task.id === job.task)?.name
      : null;
  return useMemo(
    () =>
      taskName && !job.title.name
        ? { ...job, title: { ...job.title, name: taskName } }
        : job,
    [job, taskName],
  );
}

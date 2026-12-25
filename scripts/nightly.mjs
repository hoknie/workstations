import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

function actions(path) {
  const endpoint = `repos/${process.env.GITHUB_REPOSITORY}/actions/${path}`;
  return JSON.parse(
    execFileSync("gh", ["api", endpoint], { encoding: "utf8" }),
  );
}

// Workflow concurrency serializes both cron events, even if they arrive out of order.
export function shouldRun(event, id, api = actions) {
  if (event === "workflow_dispatch") return true;
  const day = api(`runs/${id}`).created_at.slice(0, 10);
  const { workflow_runs } = api(
    `workflows/nightly.yml/runs?event=schedule&created=${day}&per_page=100`,
  );
  for (const run of workflow_runs) {
    if (
      String(run.id) === id ||
      run.status === "pending" ||
      run.status === "queued"
    )
      continue;
    const { jobs } = api(`runs/${run.id}/jobs?filter=all`);
    if (
      jobs.some(
        (job) =>
          job.name === "full" && job.started_at && job.conclusion !== "skipped",
      )
    ) {
      return false;
    }
  }
  return true;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { GITHUB_EVENT_NAME, GITHUB_RUN_ID } = process.env;
  console.log(`run=${shouldRun(GITHUB_EVENT_NAME, GITHUB_RUN_ID)}`);
}

import React, { useMemo, useState } from "react";
import { ChevronRight, History } from "lucide-react";

import { ActivityResult } from "#features/activity/ActivityResult";
import { Timeline } from "#features/operations/Timeline";

import { useActivityLog } from "#hooks/useActivityLog";

import { locale, t } from "#i18n";

import { activityLimit } from "#model/activity";
import { formatTitle } from "#model/operation";

import "#features/activity/heading.css";
import "./ActivityList.css";

export function ActivityList({ items, logs, canRead, workspace }) {
  const timestamp = useMemo(
    () =>
      new Intl.DateTimeFormat(locale, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      }),
    [locale],
  );

  const [expanded, setExpanded] = useState(null);
  const { job, loading } = useActivityLog(
    items.find((item) => item.id === expanded),
    workspace,
  );
  if (!items.length)
    return (
      <div className="activityEmpty">
        <History />
        <strong>{t("No completed actions yet")}</strong>
        <p>
          {t("Results of starts, stops and other commands will appear here.")}
        </p>
      </div>
    );
  return (
    <>
      <p>
        {t(
          "Last {count} operations in this workspace. History and logs are shared across dashboard sessions.",
          { count: activityLimit },
        )}
      </p>
      <ol className="activityList">
        {items.map((item) => {
          const open = expanded === item.id;
          const title = formatTitle(item.title);
          const extra =
            !item.title.profiles && item.names?.length > 1
              ? item.names.length - 1
              : 0;
          return (
            <li key={item.id}>
              <button
                className="activityRow"
                data-operation={item.id}
                aria-expanded={open}
                onClick={() => setExpanded(open ? null : item.id)}
              >
                <span className="activityHeading">
                  <strong title={title} aria-label={title}>
                    <span>
                      {extra
                        ? formatTitle({
                            ...item.title,
                            target:
                              item.label?.(item.names[0]) ?? item.names[0],
                          })
                        : title}
                    </span>
                    {extra > 0 && <small>+{extra}</small>}
                  </strong>
                  <span>
                    {item.finishedAt != null && (
                      <time dateTime={new Date(item.finishedAt).toISOString()}>
                        {timestamp.format(item.finishedAt)}
                      </time>
                    )}
                    {item.profile && " - " + item.profile}
                  </span>
                </span>
                <ActivityResult item={item} />
                <ChevronRight />
              </button>
              {open && (
                <div className="activityDetails">
                  {loading ? (
                    <p>{t("Loading...")}</p>
                  ) : (
                    job.restored && (
                      <p>{t("Summary without command output or logs")}</p>
                    )
                  )}
                  <Timeline
                    job={job}
                    logs={logs}
                    canRead={canRead}
                    showResult={false}
                  />
                </div>
              )}
            </li>
          );
        })}
      </ol>
    </>
  );
}

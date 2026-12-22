import React, { useMemo, useState } from "react";
import { ChevronRight, History } from "lucide-react";

import { ActivityResult } from "#features/activity/ActivityResult";
import { Timeline } from "#features/operations/Timeline";

import { locale, t } from "#i18n";

import { activityLimit } from "#model/activity";
import { formatTitle } from "#model/operation";

import "#features/activity/heading.css";
import "./ActivityList.css";

export function ActivityList({ items, logs, canRead }) {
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
          "Last {count} actions in this tab. Summaries and errors survive a reload.",
          { count: activityLimit },
        )}
      </p>
      <ol className="activityList">
        {items.map((item) => {
          const open = expanded === item.id;
          return (
            <li key={item.id}>
              <button
                className="activityRow"
                aria-expanded={open}
                onClick={() => setExpanded(open ? null : item.id)}
              >
                <span className="activityHeading">
                  <strong>{formatTitle(item.title)}</strong>
                  <span>
                    <time dateTime={new Date(item.finishedAt).toISOString()}>
                      {timestamp.format(item.finishedAt)}
                    </time>
                    {item.profile && " - " + item.profile}
                  </span>
                </span>
                <ActivityResult item={item} />
                <ChevronRight />
              </button>
              {open && (
                <div className="activityDetails">
                  {item.restored && (
                    <p>{t("Summary without command output or logs")}</p>
                  )}
                  <Timeline
                    job={item}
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

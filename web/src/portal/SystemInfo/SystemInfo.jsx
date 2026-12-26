import React from "react";
import {
  Activity,
  Boxes,
  Clock,
  Database,
  GitBranch,
  Layers,
  Network,
  Radio,
  Timer,
} from "lucide-react";

import { t } from "#i18n";

export function SystemInfo({ data }) {
  const metrics = [
    ["workspaces", Boxes, t("common.workspaces")],
    ["subscriptions", Radio, t("portal.subscriptions")],
    ["uptime", Clock, t("portal.uptime")],
    ["operations", Layers, t("portal.operations")],
    ["running", Activity, t("state.running")],
    ["queued", Timer, t("state.queued")],
    ["database", Database, t("portal.database")],
    ["protocol", Network, t("portal.protocolVersion")],
    ["version", GitBranch, t("portal.version")],
  ];
  return (
    <dl className="pt-fields pt-metrics">
      {metrics.map(([key, Icon, label]) => (
        <div key={key}>
          <dt>
            <Icon />
            {label}
          </dt>
          <dd>
            {key === "uptime"
              ? t("portal.hoursHMinutesMSecondsS", {
                  hours: Math.floor(data.uptime / 3600),
                  minutes: Math.floor(data.uptime / 60) % 60,
                  seconds: data.uptime % 60,
                })
              : data[key]}
          </dd>
        </div>
      ))}
    </dl>
  );
}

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

import { SystemMetric } from "#model/portalTypes";

export function SystemInfo({ data }) {
  const metrics = [
    [SystemMetric.Workspaces, Boxes, t("common.workspaces")],
    [SystemMetric.Subscriptions, Radio, t("portal.subscriptions")],
    [SystemMetric.Uptime, Clock, t("portal.uptime")],
    [SystemMetric.Operations, Layers, t("portal.operations")],
    [SystemMetric.Running, Activity, t("state.running")],
    [SystemMetric.Queued, Timer, t("state.queued")],
    [SystemMetric.Database, Database, t("portal.database")],
    [SystemMetric.Protocol, Network, t("portal.protocolVersion")],
    [SystemMetric.Version, GitBranch, t("portal.version")],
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
            {key === SystemMetric.Uptime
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

import React from "react";
import { Play, RotateCw, Square } from "lucide-react";

import { ResourceAction } from "#features/resources/ResourceAction";

import { t } from "#i18n";

import { filters, labels } from "#model/status";
import { can } from "#model/workspace";

export function GroupActions({ workspace, members, scope = "selection" }) {
  const titles =
    scope === "stack"
      ? {
          up: t("resources.startStack"),
          restart: t("resources.restartStack"),
          stop: t("resources.stopStack"),
        }
      : scope === "group"
        ? {
            up: t("resources.startGroup"),
            restart: t("resources.restartGroup"),
            stop: t("resources.stopGroup"),
          }
        : null;
  return [
    ["up", Play, filters.Stopped],
    ["restart", RotateCw, filters.Running],
    ["stop", Square, filters.Running],
  ].map(([action, Icon, eligible]) => {
    const targets = members.filter(
      (row) =>
        row.control !== "api" &&
        can(row, action) &&
        eligible(row) &&
        (scope !== "stack" ||
          (row.control !== "command" && (action !== "up" || row.stack_start))),
    );
    return (
      <ResourceAction
        aria-label={
          (titles ? titles[action] : t(labels[action])) +
          " (" +
          targets.length +
          ")"
        }
        key={action}
        workspace={workspace}
        action={action}
        targets={targets}
        batch
        selectedOnly={action === "restart"}
        className={titles && action === "up" ? "primary" : undefined}
      >
        <Icon />
        {titles ? (
          <>
            <span className="actionLong">{titles[action]}</span>
            <span className="actionShort">{t(labels[action])}</span>
          </>
        ) : (
          t(labels[action])
        )}{" "}
        ({targets.length})
      </ResourceAction>
    );
  });
}

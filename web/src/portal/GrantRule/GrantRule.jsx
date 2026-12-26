import React, { useState } from "react";
import { Check, Minus, Trash2, X } from "lucide-react";

import { AccessScope } from "#portal/AccessScope";

import { ChoiceBar } from "#ui/ChoiceBar";
import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

import {
  accessChoices,
  Permission,
  permissionFor,
  setPermission,
} from "#model/access";
import { PermissionAction } from "#model/accessTypes";
import { actionName } from "#model/portal";

export function GrantRule({ rule, entries, actions, edit, remove, readOnly }) {
  const [extra, extend] = useState([]);
  const choices = accessChoices(entries, rule);
  const permissions = new Set([
    ...(readOnly ? [] : actions),
    ...extra,
    ...(rule.allow || []),
    ...(rule.deny || []),
  ]);
  const modes = [
    { id: Permission.Inherit, title: t("portal.inherit"), icon: Minus },
    {
      id: Permission.Allow,
      title: t("common.allow"),
      tone: "positive",
      icon: Check,
    },
    { id: Permission.Deny, title: t("common.deny"), tone: "negative", icon: X },
  ];
  return (
    <div className="pt-panel pt-stack">
      <AccessScope
        choices={choices}
        rule
        value={rule}
        onChange={(field, id) => edit({ ...rule, [field]: id })}
      />
      {!readOnly && (
        <div className="pt-field">
          <span>{t("portal.namedActionId")}</span>
          <SearchPicker
            label={t("portal.namedActionId")}
            placeholder={t("common.add")}
            searchLabel={t("portal.searchByNameOrId")}
            items={choices.tasks.filter(
              (task) => !permissions.has("action:" + task.id),
            )}
            allowCustom
            onSelect={(id) => {
              const action = "action:" + id;
              if (!permissions.has(action)) extend([...extra, action]);
            }}
          />
        </div>
      )}
      <div className="grantList">
        {[...permissions].map((action) => {
          const mode = permissionFor(rule, action);
          const title =
            action === PermissionAction.All
              ? t("common.fullAccess")
              : actionName(action);
          return (
            <div className="grantRow" key={action}>
              <span title={action}>{title}</span>
              <ChoiceBar
                label={title}
                choices={modes}
                value={mode}
                onChange={(next) => edit(setPermission(rule, action, next))}
              />
            </div>
          );
        })}
      </div>
      {!readOnly && (
        <button type="button" onClick={remove}>
          <Trash2 />
          {t("common.remove")}
        </button>
      )}
    </div>
  );
}

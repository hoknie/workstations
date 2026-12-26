import React, { useState } from "react";

import { AccessScope } from "#portal/AccessScope";

import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

import { accessChoices } from "#model/access";
import { actionName } from "#model/portal";

export function EffectiveAccess({
  entries,
  actions,
  check,
  busy,
  decision,
  reset,
}) {
  const [scope, set] = useState({
    workspace: "",
    profile: "",
    resource: "",
    action: "view",
  });
  const choices = accessChoices(entries, scope);
  function choose(field, id) {
    reset();
    const next = { ...scope, [field]: id };
    if (field === "workspace") {
      next.profile = "";
      next.resource = "";
    }
    if (field !== "action" && next.action.startsWith("action:"))
      next.action = "view";
    set(next);
  }
  const items = actions.map((id) => ({ id, name: actionName(id) }));
  for (const task of choices.tasks)
    items.push({ id: "action:" + task.id, name: task.name });
  return (
    <form
      className="pt-stack"
      onSubmit={(e) => {
        e.preventDefault();
        check(scope);
      }}
    >
      <h3>{t("portal.effectivePermissions")}</h3>
      <fieldset disabled={busy} className="pt-stack">
        <AccessScope choices={choices} value={scope} onChange={choose} />
        <div className="pt-field">
          <span>{t("portal.action")}</span>
          <SearchPicker
            label={t("portal.action")}
            placeholder={t("portal.action")}
            searchLabel={t("portal.searchByNameOrId")}
            items={items}
            value={scope.action}
            onSelect={(id) => choose("action", id)}
          />
        </div>
        <button type="submit">{t("portal.checkPermission")}</button>
      </fieldset>
      {decision && (
        <div className="controls">
          <span className={"phase " + (decision.allowed ? "green" : "red")}>
            {decision.allowed ? t("common.allow") : t("common.deny")}
          </span>
          {[...decision.denied_by, ...decision.allowed_by].join(", ")}
        </div>
      )}
    </form>
  );
}

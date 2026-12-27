import React, { useState } from "react";
import { ArrowDownToLine, ChevronRight, History } from "lucide-react";

import { EmptyState } from "#ui/EmptyState";
import { SearchField } from "#ui/SearchField";

import { t } from "#i18n";

import { Tone } from "#model/appearance";
import { actionName, actorName, auditOutcomeLabel, date } from "#model/portal";
import {
  AuditEvent,
  AuditFormat,
  AuditOutcome,
  AuditTarget,
} from "#model/portalTypes";

import { download } from "#api/portal";

export function Audit({ rows, entries }) {
  const [query, search] = useState("");
  const [limit, show] = useState(40);
  const targets = new Map(entries.map((e) => [e.id, e.name]));
  const term = query.trim().toLowerCase();
  const label = (row) => {
    if (!row.target && row.action === AuditEvent.ConfigWrite)
      return t("portal.workstationPortal");
    if (row.target === AuditTarget.Oidc) return "SSO";
    if (row.target === AuditTarget.Session) return t("portal.session");
    return targets.get(row.target) || row.target;
  };
  const filtered = term
    ? rows.filter((r) =>
        [
          r.actor,
          r.target,
          r.action,
          r.outcome,
          label(r),
          actionName(r.action),
          auditOutcomeLabel(r),
        ]
          .join(" ")
          .toLowerCase()
          .includes(term),
      )
    : rows;
  return (
    <>
      <div className="controls">
        <SearchField
          placeholder={t("common.search")}
          value={query}
          onChange={(e) => {
            search(e.target.value);
            show(40);
          }}
        />
        {[AuditFormat.Json, AuditFormat.Csv].map((type) => (
          <button
            key={type}
            onClick={() => {
              const fields = [
                "created",
                "actor",
                "action",
                "target",
                "outcome",
              ];
              const quote = (v) =>
                '"' +
                String(v ?? "")
                  .replace(/^[=+@-]/, "'$&")
                  .replaceAll('"', '""') +
                '"';
              const data =
                type === AuditFormat.Json
                  ? JSON.stringify(rows)
                  : [
                      fields.join(","),
                      ...rows.map((row) =>
                        fields.map((k) => quote(row[k])).join(","),
                      ),
                    ].join("\n");
              download(new Blob([data]), "audit." + type);
            }}
          >
            <ArrowDownToLine />
            {type.toUpperCase()}
          </button>
        ))}
      </div>

      <div>
        {filtered.slice(0, limit).map((row) => {
          const outcome = row.outcome.split("/")[0];
          const tone = [AuditOutcome.Accepted, AuditOutcome.Succeeded].includes(
            outcome,
          )
            ? Tone.Green
            : [
                  AuditOutcome.Denied,
                  AuditOutcome.Failed,
                  AuditOutcome.Rejected,
                ].includes(outcome)
              ? Tone.Red
              : Tone.Gray;
          return (
            <details className="uiDisclosure" key={row.id}>
              <summary>
                <ChevronRight className="disclosureArrow" />
                <span className="recordText">
                  <strong>{actionName(row.action)}</strong>
                  <small>
                    {[actorName(row.actor), label(row)]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                </span>
                <span className={"phase " + tone}>
                  {auditOutcomeLabel(row)}
                </span>
                <small>{date(row.created)}</small>
              </summary>
              <code>
                {[row.actor, row.action, row.target, row.outcome]
                  .filter(Boolean)
                  .join(" · ")}
              </code>
            </details>
          );
        })}
        {!filtered.length && (
          <EmptyState icon={History}>{t("common.noEntries")}</EmptyState>
        )}
      </div>
      {limit < filtered.length && (
        <button onClick={() => show(limit + 40)}>{t("portal.showMore")}</button>
      )}
    </>
  );
}

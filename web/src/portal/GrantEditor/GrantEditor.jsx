import React from "react";
import { Plus } from "lucide-react";

import { GrantRule } from "#portal/GrantRule";

import { t } from "#i18n";

import "./GrantEditor.css";

export function GrantEditor({ grants, update, actions, entries, readOnly }) {
  return (
    <>
      {grants.map((rule, index) => (
        <GrantRule
          key={index}
          rule={rule}
          entries={entries}
          actions={actions}
          readOnly={readOnly}
          edit={(next) =>
            update(grants.map((r, i) => (index === i ? next : r)))
          }
          remove={() => update(grants.filter((_, i) => i !== index))}
        />
      ))}
      {!readOnly && (
        <button
          type="button"
          onClick={() =>
            update([
              ...grants,
              {
                workspace: "*",
                profile: "*",
                resource: "*",
                allow: [],
                deny: [],
              },
            ])
          }
        >
          <Plus />
          {t("portal.addRule")}
        </button>
      )}
    </>
  );
}

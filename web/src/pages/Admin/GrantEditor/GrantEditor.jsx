import React, { useState } from "react";
import { KeyRound } from "lucide-react";

import { Expiry } from "#pages/Admin/Expiry";
import { Lifetime } from "#pages/Admin/Lifetime";

import { t } from "#i18n";

import { Op, ServerAction } from "#model/operations";

export function GrantEditor({ titles, id, item, state, locked, send, close }) {
  const [ttl, setTtl] = useState("2592000");
  const [name, setName] = useState(id);
  const [grants, setGrants] = useState(() =>
    Object.assign(Object.create(null), item?.grants),
  );
  const actions = [
    [Op.Logs, t("common.logs")],
    [Op.Start, t("common.start")],
    [Op.Stop, t("common.stop")],
    [Op.Restart, t("common.restart")],
  ];
  const valid =
    item?.yaml ||
    ((id || Object.keys(grants).length > 0) &&
      /^[a-zA-Z0-9_-]{1,64}$/.test(name) &&
      (id || !Object.hasOwn(state.tokens ?? {}, name)));
  function toggle(resource, op, checked) {
    const next = Object.assign(Object.create(null), grants),
      values = new Set(next[resource] ?? []);
    if (checked) values.add(op);
    else values.delete(op);
    if (values.size) next[resource] = [...values];
    else delete next[resource];
    setGrants(next);
  }
  async function issue() {
    if (
      await send(
        ServerAction.Generate,
        name,
        item?.yaml ? undefined : grants,
        Number(ttl) || undefined,
      )
    )
      close();
  }
  return (
    <>
      <div className="uiFields tokenFields">
        {id ? (
          <strong>{id}</strong>
        ) : (
          <label className="uiField">
            {t("sharing.tokenName")}
            <input
              type="text"
              aria-label={t("sharing.tokenName")}
              placeholder={t("sharing.tokenName")}
              maxLength={64}
              value={name}
              disabled={locked}
              onChange={(e) => setName(e.target.value)}
            />
          </label>
        )}
        {item?.issued ? (
          <span>
            <Expiry entry={item} /> · {t("common.readOnly")}
          </span>
        ) : (
          <Lifetime value={ttl} change={setTtl} locked={locked} />
        )}
      </div>
      {item?.yaml && <p>{t("sharing.permissionsAreManagedInYaml")}</p>}
      <div className="grantRows">
        <div className="grantHead">
          <span>{t("common.resources")}</span>
          {actions.map(([op, label]) => (
            <span key={op}>{label}</span>
          ))}
        </div>
        {Object.keys({ ...state.resources, ...grants }).map((resource) => (
          <div key={resource}>
            <strong title={resource}>
              {titles.get(resource)?.trim() || resource}
            </strong>
            {actions.map(([op, label]) => {
              const checked = grants[resource]?.includes(op) ?? false;
              return (
                <label key={op} title={label}>
                  <input
                    type="checkbox"
                    aria-label={label + " - " + resource}
                    checked={checked}
                    disabled={
                      locked ||
                      !!item?.issued ||
                      !!item?.yaml ||
                      (!checked && !state.resources?.[resource]?.includes(op))
                    }
                    onChange={(e) => toggle(resource, op, e.target.checked)}
                  />
                  <span>{label}</span>
                </label>
              );
            })}
          </div>
        ))}
      </div>
      {!item?.issued && (
        <div className="grantButtons">
          <button
            className="primary"
            disabled={locked || !valid}
            onClick={issue}
          >
            <KeyRound />
            {t("sharing.issueToken")}
          </button>
        </div>
      )}
    </>
  );
}

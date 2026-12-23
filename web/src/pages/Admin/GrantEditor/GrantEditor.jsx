import React, { useState } from "react";
import { KeyRound, Trash2 } from "lucide-react";

import { Lifetime } from "#pages/Admin/Lifetime";

import { t } from "#i18n";

export function GrantEditor({
  titles,
  id,
  item,
  state,
  locked,
  send,
  close,
  revoke,
}) {
  const [ttl, setTtl] = useState("2592000");
  const [name, setName] = useState(id);
  const [grants, setGrants] = useState(() =>
    Object.assign(Object.create(null), item?.grants),
  );
  const actions = [
    ["logs", t("Logs")],
    ["start", t("Start")],
    ["stop", t("Stop")],
    ["restart", t("Restart")],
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
        "generate",
        name,
        item?.yaml ? undefined : grants,
        Number(ttl) || undefined,
      )
    )
      close();
  }
  return (
    <>
      <div className="tokenFields">
        {id ? (
          <strong>{id}</strong>
        ) : (
          <label>
            {t("Token name")}
            <input
              type="text"
              aria-label={t("Token name")}
              placeholder={t("Token name")}
              maxLength={64}
              value={name}
              disabled={locked}
              onChange={(e) => setName(e.target.value)}
            />
          </label>
        )}
        <Lifetime
          value={ttl}
          change={setTtl}
          locked={locked}
          rotate={item?.issued}
        />
      </div>
      {item?.yaml && <p>{t("Permissions are managed in YAML.")}</p>}
      <div className="grantRows">
        <div className="grantHead">
          <span>{t("Resources")}</span>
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
      <div className="grantButtons">
        {item?.issued && !item.yaml && (
          <button
            disabled={locked || !valid}
            className="primary"
            onClick={async () => {
              if (await send("update", name, grants)) close();
            }}
          >
            {t("Save permissions")}
          </button>
        )}
        {(!item?.issued || item.rotatable) && (
          <button
            className={item?.issued ? "" : "primary"}
            disabled={locked || !valid}
            onClick={issue}
          >
            <KeyRound />
            {item?.issued ? t("Rotate key") : t("Issue token")}
          </button>
        )}
        {item?.issued && (
          <button disabled={locked} className="tokenRevoke" onClick={revoke}>
            <Trash2 />
            {t("Revoke token")}
          </button>
        )}
      </div>
    </>
  );
}

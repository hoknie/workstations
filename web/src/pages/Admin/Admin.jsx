import React, { useEffect, useRef, useState } from "react";
import {
  Check,
  Clock,
  Copy,
  KeyRound,
  Radio,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";

import { Select } from "#ui/Select";

import { useAdmin } from "#hooks/useAdmin";

import { serverMessage, t } from "#i18n";

import "./Admin.css";

export function Admin({ resources, socket, online, preview, change }) {
  const {
    state,
    error,
    setError,
    secret,
    issuedName,
    hide,
    copied,
    setCopied,
    send,
    locked,
    ready,
  } = useAdmin(socket, online, preview, change);
  const [ttl, setTtl] = useState("2592000");
  const result = useRef(null);
  useEffect(() => {
    if (secret) result.current?.scrollIntoView({ block: "nearest" });
  }, [secret]);
  return (
    <main className="pageSheet">
      <h1>{t("Admin")}</h1>
      <p>{t("Access to resource status from other workstations")}</p>
      {preview ? (
        <div className="tip">
          <ShieldCheck />
          {t("Access management is disabled in the example.")}
        </div>
      ) : (
        <>
          {(!online || error) && (
            <p role="alert">
              {serverMessage(error) || t("Dashboard disconnected")}
            </p>
          )}
          <div className="pageGrid">
            <section>
              <h2>
                <Radio />
                {t("Server mode")}
              </h2>
              <p>
                {t(
                  "The API provides read access to local resource status and endpoints.",
                )}{" "}
                {t("Named tokens can also grant access to logs and controls.")}
              </p>
              <button
                role="switch"
                aria-label={t("Server mode")}
                aria-checked={!!state?.enabled}
                disabled={locked}
                onClick={() => send(state.enabled ? "disable" : "enable")}
              >
                <span className="switchTrack" />
                {!state
                  ? t("Loading...")
                  : state.enabled
                    ? t("Enabled")
                    : t("Disabled")}
              </button>
              {state?.overridden && (
                <button
                  className="link"
                  disabled={locked}
                  onClick={() => send("reset")}
                >
                  {t("Restore YAML setting")}
                </button>
              )}
              <div className="apiPath">
                <strong>GET</strong>{" "}
                {state?.url || location.origin + "/api/v1/snapshot"}
              </div>
              <small>
                {state?.listen_error
                  ? t("Startup failed")
                  : ready
                    ? t("Bearer token access")
                    : state?.enabled
                      ? t("Create a token to allow access")
                      : t("Access blocked")}{" "}
                -{" "}
                {state?.host
                  ? t("Interface {host} - port {port}", state)
                  : t("Localhost only")}
              </small>
            </section>
            <section>
              <h2>
                <KeyRound />
                {t("Access token")}
              </h2>
              <p>
                {state?.external
                  ? t(
                      "WS_PEER_KEY sets the token. Change the environment variable and restart the dashboard.",
                    )
                  : state?.has_token
                    ? t(
                        "Token created. If you replace it, update connected workstations.",
                      )
                    : t("Create a token to read status. Save it immediately.")}
              </p>
              {state?.has_token && (
                <p>
                  <Expiry entry={state} />
                </p>
              )}
              {!state?.external && (
                <>
                  {" "}
                  <Lifetime
                    value={ttl}
                    change={setTtl}
                    locked={locked}
                    rotate={state?.has_token}
                  />
                  <div className="controls">
                    <button
                      className="primary"
                      disabled={locked}
                      onClick={() =>
                        send(
                          "generate",
                          undefined,
                          undefined,
                          Number(ttl) || undefined,
                        )
                      }
                    >
                      <KeyRound />
                      {state?.has_token
                        ? t("Replace token")
                        : t("Create token")}
                    </button>
                    {state?.has_token && (
                      <button disabled={locked} onClick={() => send("revoke")}>
                        <Trash2 />
                        {t("Revoke")}
                      </button>
                    )}
                  </div>
                </>
              )}
            </section>
          </div>
          {secret && (
            <div className="tokenBox" ref={result} role="status">
              <strong>
                {t("This token is shown only once")} {issuedName}
              </strong>
              <code>{secret}</code>
              <div className="controls">
                <button
                  onClick={async () => {
                    try {
                      await navigator.clipboard.writeText(secret);
                      setCopied(true);
                    } catch {
                      setError("Copy the token manually");
                    }
                  }}
                >
                  {copied ? <Check /> : <Copy />}
                  {copied ? t("Copied") : t("Copy")}
                </button>
                <button onClick={hide}>
                  <X />
                  {t("Hide")}
                </button>
              </div>
            </div>
          )}
          {state && (
            <TokenPermissions
              titles={new Map(resources.map((row) => [row.name, row.title]))}
              state={state}
              locked={locked}
              send={send}
            />
          )}
        </>
      )}
    </main>
  );
}

function Lifetime({ value, change, locked, rotate }) {
  return (
    <label className="tokenLifetime">
      {rotate ? t("Lifetime on rotation") : t("Token lifetime")}
      <Select
        icon={Clock}
        value={value}
        disabled={locked}
        onChange={(e) => change(e.target.value)}
      >
        <option value="">{t("No expiration")}</option>
        {[1, 7, 30, 90, 365].map((days) => (
          <option key={days} value={String(days * 86400)}>
            {days === 1 ? t("1 day") : t("{days} days", { days })}
          </option>
        ))}
      </Select>
    </label>
  );
}

function Expiry({ entry }) {
  if (!entry.expires_at) return t("No expiration");
  const date = new Date(entry.expires_at * 1000);
  return (
    <time dateTime={date.toISOString()}>
      {entry.expired ? t("Expired") : t("Expires")}{" "}
      {date.toLocaleString(document.documentElement.lang)}
    </time>
  );
}

function TokenPermissions({ titles, state, locked, send }) {
  const [selected, setSelected] = useState("");
  const tokens = state.tokens ?? {};
  const current = Object.hasOwn(tokens, selected) ? selected : "";
  const item = tokens[current];
  return (
    <section className="tokenPermissions">
      <h2>
        <ShieldCheck />
        {t("Resource permissions")}
      </h2>
      <p>
        {t(
          "All tokens can read status and endpoints. Select additional permissions for each resource.",
        )}
      </p>
      <div className="tokenHeading">
        <strong>
          {t("Named tokens")} (
          {Object.values(tokens).filter((e) => e.issued).length})
        </strong>
        <button
          aria-pressed={!current}
          disabled={locked}
          onClick={() => setSelected("")}
        >
          <KeyRound />
          {t("New token")}
        </button>
      </div>
      <div className="tokenList">
        {!Object.keys(tokens).length && (
          <small>{t("No named tokens on this server")}</small>
        )}
        {Object.entries(tokens).map(([id, entry]) => (
          <button
            key={id}
            aria-pressed={id === current}
            disabled={locked}
            onClick={() => setSelected(id)}
          >
            <KeyRound />
            <span>
              <strong>{id}</strong>
              <small>
                {entry.issued ? <Expiry entry={entry} /> : t("Not issued")}
              </small>
            </span>
            <small className={entry.active ? "tokenActive" : ""}>
              {entry.yaml && (
                <ShieldCheck
                  aria-label={t("Permissions are managed in YAML.")}
                />
              )}
              {entry.active ? t("Active") : t("Inactive")}
            </small>
          </button>
        ))}
      </div>
      <GrantEditor
        titles={titles}
        key={JSON.stringify([current, item])}
        id={current}
        item={item}
        state={state}
        locked={locked}
        send={send}
        select={setSelected}
      />
    </section>
  );
}

function GrantEditor({ titles, id, item, state, locked, send, select }) {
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
      select(name);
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
            onClick={() => send("update", name, grants)}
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
          <button disabled={locked} onClick={() => send("revoke", name)}>
            <Trash2 />
            {t("Revoke token")}
          </button>
        )}
      </div>
    </>
  );
}

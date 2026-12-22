import React, { useEffect, useState } from "react";
import { Check, Copy, Eye, EyeOff, Search } from "lucide-react";

import { t } from "#i18n";

import { filterLaunchVariables, formatDotenv } from "#model/workspace";

import "./LaunchVariables.css";

export function LaunchVariables({ row, workspace }) {
  const [query, setQuery] = useState("");
  const [copy, setCopy] = useState(null);
  const [open, setOpen] = useState(false);
  const [values, setValues] = useState(null);
  const [revealed, setRevealed] = useState(null);
  const [failed, setFailed] = useState(false);
  const { socket, online, data } = workspace;
  const profile = data.profile;
  const name = row.name;
  const active = open && online && !data.preview && row.control !== "api";
  const key = revealed?.key;

  useEffect(() => {
    if (!active || (!key && values)) return;
    let cancelled = false;
    let timer;
    socket.current
      .request({ action: "variables", names: [name], profile, task: key })
      .then((response) => {
        if (cancelled) return;
        if (key) {
          setRevealed({ key, value: response.value });
          timer = setTimeout(() => setRevealed(null), 30000);
        } else {
          setValues(response.values);
        }
      })
      .catch(() => {
        if (cancelled) return;
        setFailed(true);
        setRevealed(null);
      });
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [active, name, profile, socket, key, values]);

  useEffect(() => {
    if (!copy) return;
    const timer = setTimeout(() => setCopy(null), 2000);
    return () => clearTimeout(timer);
  }, [copy]);

  async function copyValue(name, value) {
    try {
      await navigator.clipboard.writeText(value);
      setCopy({ name, ok: true });
    } catch {
      setCopy({ name, ok: false });
    }
  }

  function toggle(event) {
    setQuery("");
    setCopy(null);
    setOpen(event.currentTarget.open);
    setRevealed(null);
    setValues(null);
    setFailed(false);
  }

  if (row.control === "api") return null;
  const vars = Object.entries(row.variables || {});
  if (!vars.length && !row.compose_services?.length) return null;
  const matches = filterLaunchVariables(vars, values, revealed, query);
  const dotenv = active && values ? formatDotenv(matches) : "";
  const copiedEnv = copy?.name === ".env" && copy.ok;
  const sources = {
    control: t("Control"),
    profile: t("Profile"),
    workspace: t("Workspace"),
    cli: t("Command line"),
    inherited: t("Inherited"),
  };
  return (
    <details className="launchVariables" onToggle={toggle}>
      <summary>
        {t("Launch variables")} ({vars.length})
      </summary>
      {row.compose_services?.length > 0 && (
        <p>Compose - {row.compose_services.join(", ")}</p>
      )}
      <p>
        {row.control === "compose"
          ? t(
              "Inputs for Compose interpolation. Container variables depend on the Compose file.",
            )
          : t("Configured for the next launch. Running processes may differ.")}
      </p>
      {vars.length > 0 && (
        <>
          <p>{t("Local admins can reveal masked values for 30 seconds.")}</p>
          {failed && (
            <p role="alert">{t("Could not load launch variables.")}</p>
          )}
          {active && !values && !failed && <p>{t("Loading...")}</p>}
          <div className="variableTools">
            <label className="search">
              <Search />
              <input
                type="search"
                autoComplete="off"
                spellCheck={false}
                aria-label={t("Search by name or visible value")}
                placeholder={t("Search by name or visible value")}
                value={query}
                onChange={(event) => {
                  setQuery(event.target.value);
                  setCopy(null);
                }}
              />
              {query.trim() && (
                <span role="status">
                  {t("{count} of {total}", {
                    count: matches.length,
                    total: vars.length,
                  })}
                </span>
              )}
            </label>
            <button
              disabled={!dotenv}
              title={t(
                "Copy matching variables except masked ones, even when revealed.",
              )}
              onClick={() => copyValue(".env", dotenv)}
            >
              {copiedEnv ? <Check /> : <Copy />}
              {copiedEnv ? t("Copied") : t("Copy .env")}
            </button>
          </div>
          {matches.length === 0 && <p>{t("No matches")}</p>}
          {copy && !copy.ok && <p role="alert">{t("Copy failed")}</p>}
          <dl>
            {matches.map(
              ({ name: variable, source, masked, selected, display }) => {
                const copied = copy?.name === variable && copy.ok;
                const copyLabel =
                  (copied ? t("Copied") : t("Copy")) + " " + variable;
                const label =
                  (selected ? t("Hide") : t("Show")) + " " + variable;
                return (
                  <div key={variable}>
                    <dt>
                      <code>{variable}</code>
                      <small>
                        {Object.hasOwn(sources, source)
                          ? sources[source]
                          : t("Unknown")}
                      </small>
                    </dt>
                    <dd>
                      {display == null ? (
                        <small aria-label={t("Hidden")}>
                          {selected ? t("Loading...") : "••••••••"}
                        </small>
                      ) : (
                        <code>{display === "" ? '""' : display}</code>
                      )}
                      {display != null && (
                        <button
                          className="icon copyValue"
                          title={copyLabel}
                          aria-label={copyLabel}
                          onClick={() => copyValue(variable, display)}
                        >
                          {copied ? <Check /> : <Copy />}
                        </button>
                      )}
                      {masked && active && values && (
                        <button
                          className="icon"
                          aria-label={label}
                          title={label}
                          onClick={() => {
                            setFailed(false);
                            setRevealed(selected ? null : { key: variable });
                          }}
                        >
                          {selected ? <EyeOff /> : <Eye />}
                        </button>
                      )}
                    </dd>
                  </div>
                );
              },
            )}
          </dl>
        </>
      )}
    </details>
  );
}

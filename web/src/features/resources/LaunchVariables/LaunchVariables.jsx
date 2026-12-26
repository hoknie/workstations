import React, { useEffect, useState } from "react";
import { Check, Copy, Eye, EyeOff } from "lucide-react";

import { SearchField } from "#ui/SearchField";

import { useClipboard } from "#hooks/useClipboard";

import { t } from "#i18n";

import { PermissionAction } from "#model/accessTypes";
import { Op } from "#model/operations";
import { Control } from "#model/resources";
import { filterLaunchVariables, formatDotenv } from "#model/workspace";

import "./LaunchVariables.css";

export function LaunchVariables({ row, workspace }) {
  const [query, setQuery] = useState("");
  const { copy: copyValue, result: copy, reset } = useClipboard(row.name, 2000);
  const [open, setOpen] = useState(false);
  const [values, setValues] = useState(null);
  const [revealed, setRevealed] = useState(null);
  const [failed, setFailed] = useState(false);
  const { socket, online, data } = workspace;
  const profile = data.profile;
  const name = row.name;
  const canReveal =
    !data.portalScope || row.allowed.includes(PermissionAction.Reveal);
  const active = open && online && !data.preview && row.control !== Control.Api;
  const key = revealed?.key;

  useEffect(() => {
    if (!active || (key && !canReveal) || (!key && values)) return;
    let cancelled = false;
    let timer;
    socket.current
      .request({ action: Op.Variables, names: [name], profile, task: key })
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
  }, [active, name, profile, socket, key, values, canReveal]);

  function toggle(event) {
    setQuery("");
    reset();
    setOpen(event.currentTarget.open);
    setRevealed(null);
    setValues(null);
    setFailed(false);
  }

  if (row.control === Control.Api) return null;
  const vars = Object.entries(row.variables || {});
  if (!vars.length && !row.compose_services?.length) return null;
  const matches = filterLaunchVariables(
    vars,
    values,
    canReveal ? revealed : null,
    query,
  );
  const dotenv = active && values ? formatDotenv(matches) : "";
  const copiedEnv = copy?.name === ".env" && copy.ok;
  const sources = {
    control: t("common.control"),
    profile: t("common.profile"),
    workspace: t("common.workspace"),
    cli: t("resources.commandLine"),
    inherited: t("resources.inherited"),
  };
  return (
    <details className="launchVariables" onToggle={toggle}>
      <summary>
        {t("resources.launchVariables")} ({vars.length})
      </summary>
      {row.compose_services?.length > 0 && (
        <p>Compose - {row.compose_services.join(", ")}</p>
      )}
      <p>
        {row.control === Control.Compose
          ? t("resources.composeVariables")
          : t("profiles.nextLaunch")}
      </p>
      {vars.length > 0 && (
        <>
          {canReveal && <p>{t("resources.revealHint")}</p>}
          {failed && (
            <p role="alert">{t("resources.couldNotLoadLaunchVariables")}</p>
          )}
          {active && !values && !failed && <p>{t("common.loading")}</p>}
          <div className="variableTools">
            <SearchField
              autoComplete="off"
              spellCheck={false}
              placeholder={t("resources.searchByNameOrVisibleValue")}
              value={query}
              onChange={(event) => {
                setQuery(event.target.value);
                reset();
              }}
            >
              {query.trim() && (
                <span role="status">
                  {t("common.countOfTotal", {
                    count: matches.length,
                    total: vars.length,
                  })}
                </span>
              )}
            </SearchField>
            <button
              disabled={!dotenv}
              title={t("resources.copyHint")}
              onClick={() => copyValue(dotenv, ".env")}
            >
              {copiedEnv ? <Check /> : <Copy />}
              {copiedEnv ? t("common.copied") : t("resources.copyEnv")}
            </button>
          </div>
          {matches.length === 0 && <p>{t("common.noMatches")}</p>}
          {copy && !copy.ok && <p role="alert">{t("common.copyFailed")}</p>}
          <dl>
            {matches.map(
              ({ name: variable, source, masked, selected, display }) => {
                const copied = copy?.name === variable && copy.ok;
                const copyLabel =
                  (copied ? t("common.copied") : t("common.copy")) +
                  " " +
                  variable;
                const label =
                  (selected ? t("common.hide") : t("resources.show")) +
                  " " +
                  variable;
                return (
                  <div key={variable}>
                    <dt>
                      <code>{variable}</code>
                      <small>
                        {Object.hasOwn(sources, source)
                          ? sources[source]
                          : t("state.unknown")}
                      </small>
                    </dt>
                    <dd>
                      {display == null ? (
                        <small aria-label={t("resources.hidden")}>
                          {selected ? t("common.loading") : "••••••••"}
                        </small>
                      ) : (
                        <code>{display === "" ? '""' : display}</code>
                      )}
                      {display != null && (
                        <button
                          className="icon copyValue"
                          title={copyLabel}
                          aria-label={copyLabel}
                          onClick={() => copyValue(display, variable)}
                        >
                          {copied ? <Check /> : <Copy />}
                        </button>
                      )}
                      {canReveal && masked && active && values && (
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

import React, { useEffect, useMemo, useState } from "react";
import { ChevronLeft, Filter, RefreshCw, X } from "lucide-react";

import { LogView } from "#features/logs/LogView";

import { CopyButton } from "#ui/CopyButton";
import { SearchField } from "#ui/SearchField";
import { Select } from "#ui/Select";

import { serverMessage, t } from "#i18n";

import { OutputPhase, Tone } from "#model/appearance";
import { cleanOutput, parseLogs } from "#model/logs";
import { Op } from "#model/operations";

import "./Output.css";

export function Output({
  result,
  run,
  disabled,
  inspect,
  loadEarlier,
  storageKey,
}) {
  const levelKey = storageKey && "portal.level." + storageKey;
  const [query, setQuery] = useState("");
  const { action, names, output: rawOutput, phase } = result;
  const output =
    phase === OutputPhase.Error ? serverMessage(rawOutput) : rawOutput;
  const [level, setLevel] = useState(
    () => (levelKey && sessionStorage.getItem(levelKey)) || "",
  );
  useEffect(() => {
    if (levelKey) sessionStorage.setItem(levelKey, level);
  }, [levelKey, level]);
  const [dismissed, setDismissed] = useState(false);
  useEffect(() => setDismissed(false), [result.pageError, result.id, phase]);
  const logFailure = action === Op.Logs && phase === OutputPhase.Error;
  const pageError =
    !dismissed &&
    (logFailure ? output : result.pageError && serverMessage(result.pageError));
  const logs = action === Op.Logs && phase !== OutputPhase.Error;
  const rows = useMemo(() => (logs ? parseLogs(output) : []), [logs, output]);
  const levels = [...new Set(rows.map((r) => r.level).filter(Boolean))];
  if (level && !levels.includes(level)) levels.push(level);
  const term = query.trim().toLowerCase();
  const visible = useMemo(
    () =>
      rows.filter(
        (r) =>
          (!level || level === r.level) && r.raw.toLowerCase().includes(term),
      ),
    [rows, term, level],
  );
  const text = logs
    ? visible.map((r) => r.raw).join("\\n")
    : cleanOutput(output);
  return (
    <>
      <div className="controls">
        {names.length === 1 && (
          <button onClick={() => inspect(names[0])}>
            <ChevronLeft />
            {t("logs.backToResource")}
          </button>
        )}
        {logs && (
          <button disabled={disabled} onClick={() => run(Op.Logs, names)}>
            <RefreshCw />
            {t("logs.refreshLogs")}
          </button>
        )}
        {logs && result.hasMore && (
          <button disabled={disabled || result.loading} onClick={loadEarlier}>
            {result.loading
              ? t("common.loading")
              : t("logs.load100EarlierLines")}
          </button>
        )}
        <CopyButton key={phase} value={text} />
      </div>
      <div className="logStatus">
        <p
          role="status"
          className={
            "phase " +
            (phase === OutputPhase.Error
              ? Tone.Red
              : phase === OutputPhase.Pending || (logs && disabled)
                ? Tone.Orange
                : Tone.Green)
          }
        >
          <i />
          {logs && phase === OutputPhase.Done
            ? disabled
              ? t("common.disconnected")
              : t("logs.live")
            : t(phase)}
        </p>
        {pageError && (
          <div role="alert" title={pageError}>
            <span>{pageError}</span>
            <button
              aria-label={t("logs.dismissError")}
              onClick={() => setDismissed(true)}
            >
              <X />
            </button>
          </div>
        )}
      </div>
      {logs && phase === OutputPhase.Done && !disabled && (
        <small>
          {storageKey ? t("logs.portalLiveHint") : t("logs.liveHint")}
        </small>
      )}
      {logs && phase === OutputPhase.Done && (
        <div className="logFilters">
          <SearchField
            placeholder={t("logs.searchLogLines")}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
            }}
          />
          <Select
            icon={Filter}
            aria-label={t("logs.logLevel")}
            value={level}
            onChange={(e) => setLevel(e.target.value)}
          >
            <option value="">{t("logs.allLevels")}</option>
            {levels.map((value) => (
              <option key={value} value={value}>
                {t(value)}
              </option>
            ))}
          </Select>
        </div>
      )}
      {!logFailure &&
        phase !== OutputPhase.Pending &&
        (logs && phase === OutputPhase.Done ? (
          <LogView
            pages={result.pages}
            loadEarlier={
              result.hasMore && !disabled && !result.loading
                ? loadEarlier
                : null
            }
            rows={visible}
            total={rows.length}
            query={term}
            level={level}
          />
        ) : (
          <pre>{text || t("logs.noOutput")}</pre>
        ))}
    </>
  );
}

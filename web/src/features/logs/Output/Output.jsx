import React, { useEffect, useMemo, useState } from "react";
import { ChevronLeft, Copy, Filter, RefreshCw, Search, X } from "lucide-react";

import { LogView } from "#features/logs/LogView";

import { Select } from "#ui/Select";

import { serverMessage, t } from "#i18n";

import { cleanOutput, parseLogs } from "#model/logs";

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
  const [copy, setCopy] = useState("");
  const { action, names, output: rawOutput, phase } = result;
  const output = phase === "state.error" ? serverMessage(rawOutput) : rawOutput;
  const [level, setLevel] = useState(
    () => (levelKey && sessionStorage.getItem(levelKey)) || "",
  );
  useEffect(() => {
    if (levelKey) sessionStorage.setItem(levelKey, level);
  }, [levelKey, level]);
  const [dismissed, setDismissed] = useState(false);
  useEffect(() => setDismissed(false), [result.pageError, result.id, phase]);
  const logFailure = action === "logs" && phase === "state.error";
  const pageError =
    !dismissed &&
    (logFailure ? output : result.pageError && serverMessage(result.pageError));
  const logs = action === "logs" && phase !== "state.error";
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
  useEffect(() => setCopy(""), [text, phase]);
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
          <button disabled={disabled} onClick={() => run("logs", names)}>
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
        <button
          disabled={!text}
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(text);
              setCopy("common.copied");
            } catch {
              setCopy("common.copyFailed");
            }
          }}
        >
          <Copy />
          {t(copy || "common.copy")}
        </button>
      </div>
      <div className="logStatus">
        <p
          role="status"
          className={
            "phase " +
            (phase === "state.error"
              ? "red"
              : phase === "common.inProgress" || (logs && disabled)
                ? "orange"
                : "green")
          }
        >
          <i />
          {logs && phase === "state.done"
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
      {logs && phase === "state.done" && !disabled && (
        <small>{t("logs.liveHint")}</small>
      )}
      {logs && phase === "state.done" && (
        <div className="logFilters">
          <label className="search">
            <Search />
            <input
              type="search"
              placeholder={t("logs.searchLogLines")}
              aria-label={t("logs.searchLogLines")}
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setCopy("");
              }}
            />
          </label>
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
        phase !== "common.inProgress" &&
        (logs && phase === "state.done" ? (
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

import React, { useEffect, useMemo, useState } from "react";
import { ChevronLeft, Copy, Filter, RefreshCw, Search, X } from "lucide-react";

import { LogView } from "#features/logs/LogView";

import { Select } from "#ui/Select";

import { serverMessage, t } from "#i18n";

import { cleanOutput, parseLogs } from "#model/logs";

import "./Output.css";

export function Output({ result, run, disabled, inspect, loadEarlier }) {
  const [query, setQuery] = useState("");
  const [copy, setCopy] = useState("");
  const { action, names, output: rawOutput, phase } = result;
  const output = phase === "Error" ? serverMessage(rawOutput) : rawOutput;
  const [level, setLevel] = useState("");
  const [dismissed, setDismissed] = useState(false);
  useEffect(() => setDismissed(false), [result.pageError, result.id, phase]);
  const logFailure = action === "logs" && phase === "Error";
  const pageError =
    !dismissed &&
    (logFailure ? output : result.pageError && serverMessage(result.pageError));
  const logs = action === "logs" && phase !== "Error";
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
    ? visible.map((r) => r.raw).join("\n")
    : cleanOutput(output);
  useEffect(() => setCopy(""), [text, phase]);
  return (
    <>
      <div className="controls">
        {names.length === 1 && (
          <button onClick={() => inspect(names[0])}>
            <ChevronLeft />
            {t("Back to resource")}
          </button>
        )}
        {logs && (
          <button disabled={disabled} onClick={() => run("logs", names)}>
            <RefreshCw />
            {t("Refresh logs")}
          </button>
        )}
        {logs && result.hasMore && (
          <button disabled={disabled || result.loading} onClick={loadEarlier}>
            {result.loading ? t("Loading...") : t("Load 100 earlier lines")}
          </button>
        )}
        <button
          disabled={!text}
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(text);
              setCopy("Copied");
            } catch {
              setCopy("Copy failed");
            }
          }}
        >
          <Copy />
          {t(copy || "Copy")}
        </button>
      </div>
      <div className="logStatus">
        <p
          role="status"
          className={
            "phase " +
            (phase === "Error"
              ? "red"
              : phase === "In progress..." || (logs && disabled)
                ? "orange"
                : "green")
          }
        >
          <i />
          {logs && phase === "Done"
            ? disabled
              ? t("Disconnected")
              : t("Live")
            : t(phase)}
        </p>
        {pageError && (
          <div role="alert" title={pageError}>
            <span>{pageError}</span>
            <button
              aria-label={t("Dismiss error")}
              onClick={() => setDismissed(true)}
            >
              <X />
            </button>
          </div>
        )}
      </div>
      {logs && phase === "Done" && !disabled && (
        <small>{t("New lines arrive automatically via WebSocket")}</small>
      )}
      {logs && phase === "Done" && (
        <div className="logFilters">
          <label className="search">
            <Search />
            <input
              type="search"
              placeholder={t("Search log lines")}
              aria-label={t("Search log lines")}
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setCopy("");
              }}
            />
          </label>
          <Select
            icon={Filter}
            aria-label={t("Log level")}
            value={level}
            onChange={(e) => setLevel(e.target.value)}
          >
            <option value="">{t("All levels")}</option>
            {levels.map((value) => (
              <option key={value} value={value}>
                {t(value)}
              </option>
            ))}
          </Select>
        </div>
      )}
      {!logFailure &&
        phase !== "In progress..." &&
        (logs && phase === "Done" ? (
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
          <pre>{text || t("No output")}</pre>
        ))}
    </>
  );
}

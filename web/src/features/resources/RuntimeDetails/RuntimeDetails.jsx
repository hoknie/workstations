import React, { useState } from "react";
import { Check, Copy, Cpu, Layers, RefreshCw } from "lucide-react";

import { Badge } from "#ui/Badge";

import { useRuntime } from "#hooks/useRuntime";

import { serverMessage, t } from "#i18n";

import { splitMapping } from "#model/runtime";
import { describe, formatCpu, formatMemory, tone } from "#model/status";

import "./RuntimeDetails.css";

export function RuntimeDetails({ workspace, row }) {
  const { result, reload } = useRuntime(workspace, row.name);
  const [copied, setCopied] = useState(null);
  const info = result?.info;
  const compose = row.control === "compose";
  const Icon = compose ? Layers : Cpu;
  function copyButton(label, value) {
    const text = String(value);
    return (
      <button
        className="icon"
        title={t("Copy")}
        aria-label={t("Copy") + " - " + label}
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(text);
            setCopied(text);
          } catch {
            setCopied(false);
          }
        }}
      >
        {copied === text ? <Check /> : <Copy />}
      </button>
    );
  }
  function command(label, value) {
    if (!value) return null;
    return (
      <div className="runtimeCommand">
        <strong>{label}</strong>
        <code>{value}</code>
        {copyButton(label, value)}
      </div>
    );
  }
  function field(label, value, mode) {
    return (
      <span className="runtimeValue">
        <code>{value}</code>
        {mode && <small>{mode}</small>}
        {copyButton(label, value)}
      </span>
    );
  }
  function mappings(label, lines, kind) {
    if (!lines.length) return t("None");
    return (
      <table className="runtimeMappings" aria-label={label}>
        <thead>
          <tr>
            {(kind === "networks"
              ? [t("Network"), t("IP addresses")]
              : [t("Host"), t("Container")]
            ).map((title) => (
              <th key={title} scope="col">
                {title}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {lines.map((line, index) => {
            const [left, right] = splitMapping(kind, line);
            return (
              <tr key={index}>
                {[left, right].map((values, col) => (
                  <td key={col}>
                    {values.length
                      ? values.map((value, i) => {
                          const mode =
                            kind === "volumes" &&
                            col === 1 &&
                            value.match(/ \(r[ow]\)$/)?.[0];
                          const text = mode
                            ? value.slice(0, -mode.length)
                            : value;
                          return (
                            <div key={i}>
                              {field(text, text, mode && mode.trim())}
                            </div>
                          );
                        })
                      : "-"}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
      </table>
    );
  }
  function facts(values) {
    return (
      <dl className="runtimeFacts">
        {values.map(([label, value, wide, kind]) => {
          if (value == null) return null;
          return (
            <div key={label} className={wide ? "wide" : undefined}>
              <dt>{label}</dt>
              <dd>
                {Array.isArray(value) ? (
                  mappings(label, value, kind)
                ) : kind === "status" ? (
                  <Badge tone={tone({ state: value })}>{describe(value)}</Badge>
                ) : (
                  field(label, value)
                )}
              </dd>
            </div>
          );
        })}
      </dl>
    );
  }
  const proc = info?.process;
  return (
    <section className="runtimePanel">
      <div className="runtimeHeading">
        <h2>
          <Icon />
          {compose ? t("Containers") : t("Process")}
        </h2>
        <button
          className="icon"
          title={t("Refresh runtime details")}
          aria-label={t("Refresh runtime details")}
          onClick={() => {
            setCopied(null);
            reload();
          }}
          disabled={!workspace.online || workspace.activeJob || !result}
        >
          <RefreshCw />
        </button>
      </div>
      {!workspace.online ? (
        <small>{t("Disconnected")}</small>
      ) : !result ? (
        <small role="status">{t("Loading...")}</small>
      ) : result.error ? (
        <p role="alert">{serverMessage(result.error) || t("Unavailable")}</p>
      ) : (
        <>
          {compose ? (
            info.containers?.length ? (
              info.containers.map((container) => (
                <article key={container.id}>
                  <strong>{field(container.name, container.name)}</strong>
                  {facts([
                    [t("Runtime"), container.runtime],
                    [t("Hostname"), container.hostname],
                    [t("Status"), container.status, false, "status"],
                    [
                      t("Started"),
                      container.started &&
                      !container.started.startsWith("0001-")
                        ? new Date(container.started).toLocaleString(
                            document.documentElement.lang,
                          )
                        : "-",
                    ],
                    [t("Image"), container.image, true],
                    [t("Container ID"), container.id, true],
                    [
                      t("Networks and IPs"),
                      container.networks,
                      true,
                      "networks",
                    ],
                    [t("Ports"), container.ports, true, "ports"],
                    [t("Volumes"), container.volumes, true, "volumes"],
                  ])}
                  {command(t("Shell"), container.shell)}
                  {command(t("Container logs"), container.logs)}
                </article>
              ))
            ) : (
              <small>{t("No containers found")}</small>
            )
          ) : proc ? (
            facts([
              [t("PID"), proc.pid],
              [t("Parent PID"), proc.parent],
              [t("User"), proc.user],
              [t("User group"), proc.group],
              [t("Subprocesses"), proc.children],
              [t("Elapsed time"), proc.elapsed],
              [t("CPU usage"), formatCpu(proc.cpu_percent)],
              [t("Memory"), formatMemory(proc.rss)],
            ])
          ) : (
            <small>{t("No running process")}</small>
          )}
          {info.file && facts([[t("Log file"), info.file, true]])}
          {command(t("Logs"), info.logs)}
          {copied === false && <small role="alert">{t("Copy failed")}</small>}
        </>
      )}
    </section>
  );
}

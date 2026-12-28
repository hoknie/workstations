import React from "react";
import { Check, Copy, Cpu, Layers, RefreshCw } from "lucide-react";

import { CommandText } from "#features/resources/CommandText";

import { Badge } from "#ui/Badge";

import { useClipboard } from "#hooks/useClipboard";
import { useRuntime } from "#hooks/useRuntime";

import { serverMessage, t } from "#i18n";

import { RuntimeField } from "#model/resources";
import { Control, ResourceState } from "#model/resources";
import { splitMapping } from "#model/runtime";
import { describe, formatCpu, formatMemory, tone } from "#model/status";

import "./RuntimeDetails.css";

export function RuntimeDetails({ workspace, row }) {
  const { result, reload } = useRuntime(workspace, row.name);
  const info = result?.info;
  const { copy, result: feedback, reset } = useClipboard(info);
  const compose = row.control === Control.Compose;
  const Icon = compose ? Layers : Cpu;
  function copyButton(label, value) {
    const text = String(value);
    return (
      <button
        className="icon"
        title={t("common.copy")}
        aria-label={t("common.copy") + " - " + label}
        onClick={() => copy(text, label)}
      >
        {feedback?.ok && feedback.name === label ? <Check /> : <Copy />}
      </button>
    );
  }
  function command(label, value) {
    if (!value) return null;
    return (
      <div className="runtimeCommand">
        <strong>{label}</strong>
        <code>
          <CommandText value={value} />
        </code>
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
    if (!lines.length) return t("common.none");
    return (
      <table className="runtimeMappings" aria-label={label}>
        <thead>
          <tr>
            {(kind === RuntimeField.Networks
              ? [t("resources.network"), t("resources.ipAddresses")]
              : [t("resources.host"), t("resources.container")]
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
                            kind === RuntimeField.Volumes &&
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
                ) : kind === RuntimeField.Status ? (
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
          {compose ? t("resources.containers") : t("resources.process")}
        </h2>
        <button
          className="icon"
          title={t("resources.refreshRuntimeDetails")}
          aria-label={t("resources.refreshRuntimeDetails")}
          onClick={() => {
            reset();
            reload();
          }}
          disabled={!workspace.online || workspace.activeJob || !result}
        >
          <RefreshCw />
        </button>
      </div>
      {!workspace.online ? (
        <small>{t("common.disconnected")}</small>
      ) : !result ? (
        <small role="status">{t("common.loading")}</small>
      ) : result.error ? (
        <p role="alert">
          {row.control === Control.Compose &&
          row.state === ResourceState.Unknown &&
          result.error === t("resources.requestRefused")
            ? t("resources.composeHint")
            : serverMessage(result.error) || t("state.unavailable")}
        </p>
      ) : (
        <>
          {compose ? (
            info.containers?.length ? (
              info.containers.map((container) => (
                <article key={container.id}>
                  <strong>{field(container.name, container.name)}</strong>
                  {facts([
                    [t("resources.runtime"), container.runtime],
                    [t("resources.hostname"), container.hostname],
                    [
                      t("common.status"),
                      container.status,
                      false,
                      RuntimeField.Status,
                    ],
                    [
                      t("state.started"),
                      container.started &&
                      !container.started.startsWith("0001-")
                        ? new Date(container.started).toLocaleString(
                            document.documentElement.lang,
                          )
                        : "-",
                    ],
                    [t("resources.image"), container.image, true],
                    [t("resources.containerId"), container.id, true],
                    [
                      t("resources.networksAndIps"),
                      container.networks,
                      true,
                      RuntimeField.Networks,
                    ],
                    [
                      t("common.ports"),
                      container.ports,
                      true,
                      RuntimeField.Ports,
                    ],
                    [
                      t("resources.volumes"),
                      container.volumes,
                      true,
                      RuntimeField.Volumes,
                    ],
                  ])}
                  {command(t("resources.shell"), container.shell)}
                  {command(t("resources.containerLogs"), container.logs)}
                </article>
              ))
            ) : (
              <small>{t("resources.noContainersFound")}</small>
            )
          ) : proc ? (
            facts([
              [t("common.pid"), proc.pid],
              [t("resources.parentPid"), proc.parent],
              [t("resources.user"), proc.user],
              [t("resources.userGroup"), proc.group],
              [t("resources.subprocesses"), proc.children],
              [t("resources.elapsedTime"), proc.elapsed],
              [t("resources.cpuUsage"), formatCpu(proc.cpu_percent)],
              [t("resources.memory"), formatMemory(proc.rss)],
            ])
          ) : (
            <small>{t("resources.noRunningProcess")}</small>
          )}
          {info.file && facts([[t("resources.logFile"), info.file, true]])}
          {command(t("common.logs"), info.logs)}
          {feedback?.ok === false && (
            <small role="alert">{t("common.copyFailed")}</small>
          )}
        </>
      )}
    </section>
  );
}

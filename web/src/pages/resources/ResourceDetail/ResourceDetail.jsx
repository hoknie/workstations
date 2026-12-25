import React from "react";
import {
  Box,
  ChevronLeft,
  ChevronRight,
  Network,
  Play,
  Server,
  Tag,
} from "lucide-react";

import { RelatedList } from "#pages/resources/RelatedList";

import { Actions } from "#features/resources/Actions";
import { Addresses } from "#features/resources/Addresses";
import { BindingPin } from "#features/resources/BindingPin";
import { EnvironmentSelector } from "#features/resources/EnvironmentSelector";
import { iconFor } from "#features/resources/icons";
import { LaunchVariables } from "#features/resources/LaunchVariables";
import { ProfileSelector } from "#features/resources/ProfileSelector";
import { ResourceBadge } from "#features/resources/ResourceBadge";
import { RuntimeDetails } from "#features/resources/RuntimeDetails";

import { serverMessage, t } from "#i18n";

import { describe } from "#model/status";
import { groups, methods, rowTags, tagInfo } from "#model/workspace";

import "./ResourceDetail.css";

export function ResourceDetail({
  workspace,
  selected,
  inspect,
  route,
  visit,
  showTag,
}) {
  const { data, disabled, run } = workspace;
  const all = data.services;
  const usedBy = all
    .filter((s) => s.dependencies.includes(selected.name))
    .map((s) => s.name);
  const linked = all
    .filter(
      (r) =>
        selected.links?.includes(r.name) || r.links?.includes(selected.name),
    )
    .map((r) => r.name);
  function related(names) {
    return names.length
      ? names.map((name) => {
          const dep = all.find((s) => s.name === name);
          return dep ? (
            <button
              key={name}
              className="link relatedResource"
              title={name}
              onClick={() => inspect(name)}
            >
              <span>{dep.title || name.replace(/^i:/, "")}</span>
              <ResourceBadge s={dep} />
              <ChevronRight />
            </button>
          ) : (
            name
          );
        })
      : t("None");
  }

  const DetailIcon =
    selected && iconFor(selected.icon, selected.kind === "app" ? Box : Server);
  return (
    <main className="pageSheet detailPage">
      <button
        className="link backLink"
        onClick={() => {
          if (history.state?.detailDepth)
            history.go(-history.state.detailDepth);
          else visit(route.view);
        }}
      >
        <ChevronLeft />
        {route.view === "map"
          ? t("Back to map")
          : route.view === "environments"
            ? t("Back to environments")
            : t("Back to resources")}
      </button>
      <section className="identity">
        <div className="identityTop">
          <b>
            <DetailIcon />
          </b>
          <div>
            <small>
              {t(groups[selected.kind])} - {selected.name}
            </small>
            <h1>{selected.title || selected.name}</h1>
          </div>
          <ResourceBadge s={selected} />
        </div>
        {selected.description && <p>{selected.description}</p>}
        <div className="controls tags">
          {rowTags(data, selected).map((t) => {
            const info = tagInfo(data, selected.kind, t);
            return (
              <button
                key={t}
                onClick={() => {
                  showTag(selected.kind, t);
                }}
              >
                {info.color ? (
                  <span
                    className="tagDot"
                    style={{ backgroundColor: info.color }}
                  />
                ) : (
                  <Tag />
                )}
                {info.name}
              </button>
            );
          })}
        </div>
        <dl className="facts">
          <div>
            <dt>{t("Environment")}</dt>
            <dd>
              <EnvironmentSelector row={selected} workspace={workspace} />
            </dd>
          </div>
          <div>
            <dt>{t("Control")}</dt>
            <dd>
              {t(methods[selected.control]) || selected.control}
              {selected.ssh && " - SSH"}
              {selected.connection && " - " + selected.connection}
              <BindingPin row={selected} field="control" />
            </dd>
          </div>
          <div>
            <dt>{t("Profile")}</dt>
            <dd>
              <ProfileSelector workspace={workspace} />
            </dd>
          </div>
        </dl>
        {selected.detail && (
          <p className="detail">{serverMessage(selected.detail)}</p>
        )}
        {selected.status && <p>{serverMessage(describe(selected.status))}</p>}
        {!data.preview && <Actions s={selected} workspace={workspace} full />}
      </section>
      <div className="pageGrid">
        {!!selected.actions?.length && (
          <section>
            <h3>{t("Actions")}</h3>
            <div className="controls tasks">
              {selected.actions.map((t) => (
                <button
                  key={t.id}
                  disabled={disabled || data.preview}
                  onClick={() => run("action", [selected.name], { task: t })}
                >
                  <Play />
                  {t.name}
                </button>
              ))}
            </div>
          </section>
        )}
        <Addresses
          title={t("Endpoints")}
          values={selected.endpoints}
          ports={selected.ports}
        />
        <section className="dependenciesPanel">
          <h3>
            <Network />
            {t("Dependencies")} ({selected.dependencies.length})
          </h3>
          <RelatedList>{related(selected.dependencies)}</RelatedList>
        </section>
        <section>
          <h3>
            {t("Used by")} ({usedBy.length})
          </h3>
          <RelatedList>{related(usedBy)}</RelatedList>
        </section>
        {!!linked.length && (
          <section>
            <h3>{t("Links")}</h3>
            {related(linked)}
          </section>
        )}
        <Addresses
          title={t("Web links")}
          values={selected.urls?.filter(
            (url) => !Object.values(selected.endpoints || {}).includes(url),
          )}
        />
        {!data.preview && ["local", "compose"].includes(selected.control) && (
          <RuntimeDetails
            key={JSON.stringify([
              selected.name,
              data.profile,
              selected.scope,
              selected.control,
              selected.connection,
              selected.state,
              workspace.bindingRevision,
              workspace.online,
              workspace.activeJob,
            ])}
            workspace={workspace}
            row={selected}
          />
        )}
        {selected.control !== "api" &&
          (selected.launch ||
            Object.keys(selected.variables ?? {}).length > 0 ||
            !!selected.compose_services?.length) && (
            <section className="launchPanel">
              <h2>{t("Launch configuration")}</h2>
              <LaunchVariables
                key={JSON.stringify([
                  selected.name,
                  data.profile,
                  selected.scope,
                  selected.control,
                  selected.connection,
                  workspace.online,
                ])}
                row={selected}
                workspace={workspace}
              />
              {selected.launch && (
                <details className="launchSettings" key={selected.name}>
                  <summary>{t("Launch settings")}</summary>
                  <small>
                    {t(
                      "Configured for the next launch. Running processes may differ.",
                    )}
                  </small>
                  <dl>
                    {[
                      ["source_dir", t("Source directory")],
                      ["workspace", t("Working directory")],
                      ["autostart", t("Start with stack")],
                      ["wait_healthy", t("Wait for health")],
                      ["signal", t("Stop signal")],
                      ["stop_timeout", t("Stop timeout")],
                      ["healthcheck", t("Health check")],
                      ["interval", t("Check interval")],
                      ["timeout", t("Check timeout")],
                      ["retries", t("Attempts")],
                    ].map(([key, label]) => {
                      const item = selected.launch[key];
                      if (!item) return null;
                      return (
                        <div
                          key={key}
                          className={
                            key === "source_dir" || key === "workspace"
                              ? "launchPath"
                              : undefined
                          }
                        >
                          <dt>{label}</dt>
                          <dd>
                            {typeof item.value === "boolean"
                              ? item.value
                                ? t("Enabled")
                                : t("Disabled")
                              : item.value}
                          </dd>
                          <small>
                            {item.configured ? t("Configured") : t("Default")}
                          </small>
                        </div>
                      );
                    })}
                  </dl>
                </details>
              )}
            </section>
          )}
      </div>
    </main>
  );
}

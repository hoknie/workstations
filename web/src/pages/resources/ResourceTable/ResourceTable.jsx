import React from "react";
import { Box, Info, Layers } from "lucide-react";

import { Selection } from "#pages/resources/Selection";

import { Stage } from "#features/operations/Stage";
import { WaitReason } from "#features/operations/WaitReason";
import { Actions } from "#features/resources/Actions";
import { Address } from "#features/resources/Address";
import { Dependencies } from "#features/resources/Dependencies";
import { EnvironmentSelector } from "#features/resources/EnvironmentSelector";
import { iconFor } from "#features/resources/icons";
import { ResourceBadge } from "#features/resources/ResourceBadge";

import { t } from "#i18n";

import { Control, ResourceKind } from "#model/resources";
import { groups, rowTags, tagInfo, webUrl } from "#model/workspace";

import "./ResourceTable.css";

export function ResourceTable({ workspace, selection, visible, inspect }) {
  const { data, job, activeJob } = workspace;
  const { checked, toggle } = selection;
  const all = data.services;

  return (
    <>
      {Object.entries(groups).map(([kind, title]) => {
        const rows = visible.filter((s) => s.kind === kind);
        if (!rows.length) return null;
        return (
          <section key={kind} className={"uiPanel table " + kind}>
            <div className="row head">
              <div>
                {!data.preview && (
                  <Selection
                    rows={rows}
                    checked={checked}
                    toggle={toggle}
                    title={t("resources.selectAll") + " - " + t(title)}
                  />
                )}
                {t(title)} <small>{rows.length}</small>
              </div>
              <span>{t("common.status")}</span>
              <span>{t("common.environment")}</span>
              <span>{t("resources.connections")}</span>
              <span>{data.preview ? "" : t("common.actions")}</span>
            </div>
            {rows.map((s) => {
              const Icon = iconFor(
                s.icon,
                kind === ResourceKind.App ? Box : Layers,
              );
              const address =
                Object.entries(s.endpoints || {}).find(([, url]) =>
                  webUrl(url),
                ) || Object.entries(s.endpoints || {})[0];
              return (
                <div
                  key={s.name}
                  data-resource={s.name}
                  className={
                    "row " + (checked.includes(s.name) ? "chosen" : "")
                  }
                >
                  <div className="resource">
                    {!data.preview && (
                      <Selection
                        rows={[s]}
                        checked={checked}
                        toggle={toggle}
                        title={t("resources.select") + " " + s.name}
                      />
                    )}
                    <button
                      className="name"
                      onClick={() => inspect(s.name)}
                      title={
                        s.description ||
                        t("resources.openResource") + " - " + s.name
                      }
                    >
                      <b>
                        <Icon />
                      </b>
                      <span>
                        {s.title || s.name.replace(/^i:/, "")}
                        <span className="resourceMeta">
                          {rowTags(data, s).map((tag) => {
                            const info = tagInfo(data, s.kind, tag);
                            return (
                              <span className="resourceTag" key={tag}>
                                {info.color && (
                                  <span
                                    className="tagDot"
                                    style={{ backgroundColor: info.color }}
                                  />
                                )}
                                #{info.name}
                              </span>
                            );
                          })}
                        </span>
                      </span>
                    </button>
                  </div>
                  {activeJob && !job.background && job.resources.has(s.name) ? (
                    <Stage stage={job.resources.get(s.name).stage} />
                  ) : (
                    <ResourceBadge s={s} />
                  )}
                  <EnvironmentSelector row={s} workspace={workspace} compact />
                  <div className="connections">
                    {address ? (
                      <Address name={address[0]} value={address[1]} compact />
                    ) : (
                      <small>{s.ports.join(", ") || "-"}</small>
                    )}
                    {(s.dependencies.length > 0 || s.links?.length > 0) && (
                      <Dependencies row={s} all={all} inspect={inspect} />
                    )}
                  </div>
                  <div className="end">
                    {!data.preview && <Actions s={s} workspace={workspace} />}
                    <button
                      className="icon"
                      onClick={() => inspect(s.name)}
                      title={
                        [Control.Local, Control.Compose].includes(s.control)
                          ? t("resources.runtimeDetailsAndCommands")
                          : t("common.details")
                      }
                      aria-label={t("common.details") + " - " + s.name}
                    >
                      <Info />
                    </button>
                  </div>
                  <WaitReason wait={workspace.waits?.get(s.name)} />
                </div>
              );
            })}
          </section>
        );
      })}
    </>
  );
}

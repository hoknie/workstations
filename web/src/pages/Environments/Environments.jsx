import React, { useEffect, useState } from "react";
import {
  Box,
  Check,
  ChevronRight,
  Cloud,
  Layers,
  LockKeyhole,
  Monitor,
  Pin,
  Server,
} from "lucide-react";

import { iconFor } from "#features/resources/icons";
import { ProfilePicker } from "#features/resources/ProfilePicker";
import { ProfileSelector } from "#features/resources/ProfileSelector";

import { serverMessage, t } from "#i18n";

import { Op } from "#model/operations";
import { ResourceKind, ScopeType } from "#model/resources";
import { groups, methods } from "#model/workspace";

import "./Environments.css";

export function Environments({ workspace, inspect }) {
  const { data, socket, online, scopeName, bindingRevision } = workspace;
  const [choice, setChoice] = useState(
    () => globalThis.history?.state?.previewProfile,
  );
  const [preview, setPreview] = useState(null);
  const previewAllowed =
    !data.portalScope || data.allowed.includes(Op.Placement);
  const profiles = data.default_profile
    ? data.profiles
    : [
        { id: "", name: t("profiles.baseSettings"), scope: data.default_scope },
        ...data.profiles,
      ];
  const profile =
    previewAllowed && profiles.some((p) => p.id === choice)
      ? choice
      : data.profile;
  const active = profile === data.profile;
  const selected = profiles.find((item) => item.id === profile);

  function select(id) {
    const previewProfile = id === data.profile ? null : id;
    history.replaceState({ ...history.state, previewProfile }, "");
    setChoice(previewProfile);
  }

  useEffect(() => {
    if (active || !online) return;
    let current = true;
    socket.current
      .request({ action: Op.Placement, profile })
      .then((result) => {
        if (current) setPreview(result);
      })
      .catch((error) => {
        if (current)
          setPreview({ profile, error: error.cause ?? error.message });
      });
    return () => {
      current = false;
    };
  }, [profile, active, online, socket, bindingRevision]);

  const result = preview?.profile === profile ? preview : null;
  const resources = active ? data.services : result?.resources;
  const details = new Map(data.services.map((row) => [row.name, row]));
  return (
    <main className="pageSheet environmentPage">
      <h1>{t("profiles.environmentsAndProfiles")}</h1>
      <p>{t("profiles.previewHint")}</p>
      <div className="pageGrid environmentLayout">
        <section className="profileBrowser" aria-label={t("common.profiles")}>
          <h2>
            <Layers />
            {t("common.profiles")}
            <small>{profiles.length}</small>
          </h2>
          <ProfilePicker
            profiles={profiles}
            value={profile}
            active={data.profile}
            defaultId={data.default_profile}
            disabled={!previewAllowed}
            onSelect={select}
          />
          <div className="profileOptions">
            {profiles.map((item) => (
              <button
                key={item.id}
                disabled={!previewAllowed}
                aria-pressed={item.id === profile}
                onClick={() => select(item.id)}
              >
                <strong>{item.name || item.id}</strong>
                <code>{item.id}</code>
                {item.id === profile && <Check />}
                {item.id === data.profile && (
                  <small className="activeProfile">
                    {t("common.activeProfile")}
                  </small>
                )}
                {item.id === data.default_profile && (
                  <small>{t("common.default")}</small>
                )}
              </button>
            ))}
          </div>
        </section>
        <div className="scopeList" aria-live="polite">
          <div className="scopeHeading">
            <div>
              <h2>{selected?.name || profile}</h2>
              <small>
                {t("profiles.profileScope")} ·{" "}
                {scopeName(active ? data.target : selected?.scope)}
              </small>
              {!active && <p>{t("resources.detailsHint")}</p>}
            </div>
            {!active && (
              <ProfileSelector
                workspace={workspace}
                apply={profile}
                disabled={!resources}
              />
            )}
          </div>
          {!online ? (
            <p role="status">{t("common.disconnected")}</p>
          ) : (
            !resources && (
              <p role="status">
                {result?.error
                  ? serverMessage(result.error)
                  : t("common.loading")}
              </p>
            )
          )}
          {resources &&
            data.scopes.map((scope) => {
              const local = scope.type === ScopeType.Local;
              const title = scope.name || scope.id;
              const type = local ? t("common.local") : scope.type;
              const Icon = local ? Monitor : Cloud;
              const rows = resources.filter((row) => row.scope === scope.id);
              return (
                <section key={scope.id} className="scopeCard">
                  <div className="scopeTitle">
                    <span className="scopeIcon">
                      <Icon />
                    </span>
                    <div>
                      <h2>{title}</h2>
                      {title.toLowerCase() !== scope.id.toLowerCase() && (
                        <code>{scope.id}</code>
                      )}
                    </div>
                    {![title, scope.id].some(
                      (text) => text.toLowerCase() === type.toLowerCase(),
                    ) && <small>{type}</small>}
                    {(!local || scope.read_only || data.preview) && (
                      <small>
                        <LockKeyhole />
                        {t("common.readOnly")}
                      </small>
                    )}
                  </div>
                  {!rows.length && (
                    <p>{t("profiles.noResourcesInThisProfile")}</p>
                  )}
                  {Object.entries(groups).map(([kind, label]) => {
                    const items = rows.filter(
                      (row) => details.get(row.name)?.kind === kind,
                    );
                    if (!items.length) return null;
                    return (
                      <div className="placementGroup" key={kind}>
                        <h3>
                          {t(label)}
                          <small>{items.length}</small>
                        </h3>
                        <ul>
                          {items.map((row) => {
                            const detail = details.get(row.name);
                            const ResourceIcon = iconFor(
                              detail.icon,
                              kind === ResourceKind.App ? Box : Server,
                            );
                            return (
                              <li key={row.name} title={row.name}>
                                <button
                                  onClick={() => inspect(row.name)}
                                  aria-label={
                                    t("common.details") + " - " + row.name
                                  }
                                >
                                  <ResourceIcon />
                                  <span>{detail.title || row.name}</span>
                                  {row.binding && (
                                    <Pin
                                      aria-label={t("common.manualBinding")}
                                    />
                                  )}
                                  <small>{t(methods[row.control])}</small>
                                  <ChevronRight />
                                </button>
                              </li>
                            );
                          })}
                        </ul>
                      </div>
                    );
                  })}
                </section>
              );
            })}
        </div>
      </div>
    </main>
  );
}

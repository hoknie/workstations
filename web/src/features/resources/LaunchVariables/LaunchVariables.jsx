import React from "react";

import { t } from "#i18n";

import "./LaunchVariables.css";

export function LaunchVariables({ row }) {
  if (row.control === "api") return null;
  const vars = Object.entries(row.variables || {});
  if (!vars.length && !row.compose_services?.length) return null;
  const sources = {
    control: t("Control"),
    profile: t("Profile"),
    workspace: t("Workspace"),
    cli: t("Command line"),
    inherited: t("Inherited"),
  };
  return (
    <details className="launchVariables">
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
          <p>{t("Only safe values listed in env.public are shown.")}</p>
          <dl>
            {vars.map(([key, { value, source }]) => (
              <div key={key}>
                <dt>
                  <code>{key}</code>
                  <small>
                    {Object.hasOwn(sources, source)
                      ? sources[source]
                      : t("Unknown")}
                  </small>
                </dt>
                <dd>
                  {value == null ? (
                    <small>{t("Hidden")}</small>
                  ) : (
                    <code>{value === "" ? '""' : value}</code>
                  )}
                </dd>
              </div>
            ))}
          </dl>
        </>
      )}
    </details>
  );
}

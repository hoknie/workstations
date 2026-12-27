import React from "react";
import { ExternalLink, Package, RefreshCw, Tag } from "lucide-react";

import { Record } from "#ui/Record";

import { useLatestRelease } from "#hooks/useLatestRelease";

import { t } from "#i18n";

import { date } from "#model/portal";

export function About({ api, version }) {
  const { release, refresh } = useLatestRelease(api);
  const checking = release === undefined;
  const releases = "https://github.com/hoknie/workstations/releases";
  return (
    <>
      <Record
        icon={Package}
        title={t("portal.workstationPortal")}
        meta={t("portal.currentVersion") + " · v" + version}
      />
      <div role="status">
        {release ? (
          <Record
            icon={Tag}
            title={
              release.update
                ? t("portal.updateAvailable")
                : t("portal.noUpdate")
            }
            meta={[
              t("portal.latestStable"),
              "v" + release.version,
              release.published && date(release.published),
            ]
              .filter(Boolean)
              .join(" · ")}
          />
        ) : (
          <Record
            icon={Tag}
            title={
              checking
                ? t("portal.checkingUpdates")
                : t("portal.updateUnavailable")
            }
          />
        )}
      </div>
      <div className="controls">
        <button disabled={checking} onClick={refresh}>
          <RefreshCw />
          {t("portal.checkForUpdates")}
        </button>
        <a
          href={release ? releases + "/tag/v" + release.version : releases}
          target="_blank"
          rel="noopener noreferrer"
        >
          {t("portal.releaseNotes")} <ExternalLink aria-hidden="true" />
        </a>
      </div>
    </>
  );
}

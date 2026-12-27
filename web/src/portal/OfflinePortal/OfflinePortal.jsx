import React, { useEffect, useState } from "react";
import { WifiOff } from "lucide-react";

import { ResourceRecords } from "#portal/ResourceRecords";

import { t } from "#i18n";

import { date, offlineEntries } from "#model/portal";

import "./OfflinePortal.css";

export function OfflinePortal({ retry, personal = false, unsaved = false }) {
  const [entries, setEntries] = useState(() => offlineEntries(personal));
  useEffect(() => {
    const update = () => setEntries(offlineEntries(personal));
    const expires = Math.min(...entries.map((entry) => entry.expires));
    const timer = entries.length
      ? setTimeout(update, Math.min(2147483647, expires - Date.now()))
      : undefined;
    window.addEventListener("pageshow", update);
    document.addEventListener("visibilitychange", update);
    window.addEventListener("storage", update);
    window.addEventListener("online", retry);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("pageshow", update);
      document.removeEventListener("visibilitychange", update);
      window.removeEventListener("storage", update);
      window.removeEventListener("online", retry);
    };
  }, [entries, retry, personal]);
  return (
    <>
      <header className="uiHeader pt-offline">
        <strong role="status">
          <WifiOff />
          {t("state.offline")} · {t("common.readOnly")}
        </strong>
        <button onClick={retry}>{t("common.retry")}</button>
      </header>
      <main className="pt-main uiStack">
        <h1>{t("portal.workstationPortal")}</h1>
        {unsaved && <p role="status">{t("portal.preferencesUnsaved")}</p>}
        {!entries.length && <p>{t("portal.noStatusYet")}</p>}
        {entries.map(({ key, name, data, updated }) => (
          <section className="uiCard uiStack" key={key}>
            <h2>{name}</h2>
            <small>
              {t("common.updatedAt")} {date(updated)}
            </small>
            <ResourceRecords
              entry={{ offline: true, data, services: data.services }}
            />
          </section>
        ))}
      </main>
    </>
  );
}

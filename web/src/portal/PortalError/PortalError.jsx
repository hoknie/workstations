import React from "react";
import { LogIn } from "lucide-react";

import { t } from "#i18n";

export function PortalError({ error, reauthenticate }) {
  if (!error.reauth) return <p role="alert">{error.message}</p>;
  return (
    <div className="pt-stack">
      <p role="status">{t("portal.reauthenticate")}</p>
      <button className="primary" onClick={reauthenticate} type="button">
        <LogIn />
        {t("portal.continueWithSingleSignOn")}
      </button>
    </div>
  );
}

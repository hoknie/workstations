import React, { useEffect, useState } from "react";
import { ChevronRight, KeyRound, ShieldCheck } from "lucide-react";

import { Expiry } from "#pages/Admin/Expiry";
import { GrantEditor } from "#pages/Admin/GrantEditor";

import { Drawer } from "#ui/Drawer";

import { serverMessage, t } from "#i18n";

export function TokenPermissions({ titles, state, locked, send, error }) {
  const [dialog, setDialog] = useState(null);
  const tokens = state.tokens ?? {};
  const id = dialog?.id ?? "";
  const item = Object.hasOwn(tokens, id) ? tokens[id] : null;

  const close = () => setDialog(null);
  useEffect(() => {
    if (id && !item) close();
  }, [id, item]);
  return (
    <section className="uiPanel uiStack tokenPermissions">
      <h2>
        <ShieldCheck />
        {t("sharing.resourcePermissions")}
      </h2>
      <p>{t("sharing.scopeHint")}</p>
      <div className="tokenHeading">
        <strong>
          {t("sharing.namedTokens")} (
          {Object.values(tokens).filter((e) => e.issued).length})
        </strong>
        <button
          className="primary"
          aria-haspopup="dialog"
          disabled={locked}
          onClick={() => setDialog({ id: "" })}
        >
          <KeyRound />
          {t("sharing.newToken")}
        </button>
      </div>
      <div className="tokenList">
        {!Object.keys(tokens).length && (
          <small>{t("sharing.noNamedTokensOnThisServer")}</small>
        )}
        {Object.entries(tokens).map(([id, entry]) => (
          <div className="tokenRow" key={id}>
            <button
              className="tokenEdit"
              aria-haspopup="dialog"
              title={t("sharing.resourcePermissions")}
              disabled={locked}
              onClick={() => setDialog({ id })}
            >
              <KeyRound />
              <span>
                <strong>{id}</strong>
                <small>
                  {entry.issued ? (
                    <Expiry entry={entry} />
                  ) : (
                    t("sharing.notIssued")
                  )}
                </small>
              </span>
              <small className={entry.active ? "tokenActive" : ""}>
                {entry.yaml && (
                  <ShieldCheck
                    aria-label={t("sharing.permissionsAreManagedInYaml")}
                  />
                )}
                {entry.active ? t("sharing.active") : t("sharing.inactive")}
              </small>
              <ChevronRight />
            </button>
          </div>
        ))}
      </div>
      {dialog && (!id || item) && (
        <Drawer
          centered
          close={close}
          title={id ? t("sharing.resourcePermissions") : t("sharing.newToken")}
        >
          {error && <p role="alert">{serverMessage(error)}</p>}
          <GrantEditor
            titles={titles}
            key={JSON.stringify([id, item])}
            id={id}
            item={item}
            state={state}
            locked={locked}
            send={send}
            close={close}
          />
        </Drawer>
      )}
    </section>
  );
}

import React, { useEffect, useState } from "react";
import { ChevronRight, KeyRound, ShieldCheck, Trash2 } from "lucide-react";

import { Expiry } from "#pages/Admin/Expiry";
import { GrantEditor } from "#pages/Admin/GrantEditor";

import { Drawer } from "#ui/Drawer";

import { serverMessage, t } from "#i18n";

export function TokenPermissions({ titles, state, locked, send, error }) {
  const [dialog, setDialog] = useState(null);
  const tokens = state.tokens ?? {};
  const id = dialog?.id ?? "";
  const item = Object.hasOwn(tokens, id) ? tokens[id] : null;
  const revoke = dialog?.revoke;
  const close = () => setDialog(null);
  useEffect(() => {
    if ((id && !item) || (revoke && !item?.issued)) close();
  }, [id, item, revoke]);
  return (
    <section className="tokenPermissions">
      <h2>
        <ShieldCheck />
        {t("Resource permissions")}
      </h2>
      <p>
        {t(
          "All tokens can read status and endpoints. Select additional permissions for each resource.",
        )}
      </p>
      <div className="tokenHeading">
        <strong>
          {t("Named tokens")} (
          {Object.values(tokens).filter((e) => e.issued).length})
        </strong>
        <button
          className="primary"
          aria-haspopup="dialog"
          disabled={locked}
          onClick={() => setDialog({ id: "" })}
        >
          <KeyRound />
          {t("New token")}
        </button>
      </div>
      <div className="tokenList">
        {!Object.keys(tokens).length && (
          <small>{t("No named tokens on this server")}</small>
        )}
        {Object.entries(tokens).map(([id, entry]) => (
          <div className="tokenRow" key={id}>
            <button
              className="tokenEdit"
              aria-haspopup="dialog"
              title={t("Resource permissions")}
              disabled={locked}
              onClick={() => setDialog({ id })}
            >
              <KeyRound />
              <span>
                <strong>{id}</strong>
                <small>
                  {entry.issued ? <Expiry entry={entry} /> : t("Not issued")}
                </small>
              </span>
              <small className={entry.active ? "tokenActive" : ""}>
                {entry.yaml && (
                  <ShieldCheck
                    aria-label={t("Permissions are managed in YAML.")}
                  />
                )}
                {entry.active ? t("Active") : t("Inactive")}
              </small>
              <ChevronRight />
            </button>
            {entry.issued && (
              <button
                className="tokenRevoke"
                aria-haspopup="dialog"
                aria-label={t("Revoke token") + " - " + id}
                title={t("Revoke token") + " - " + id}
                disabled={locked}
                onClick={() => setDialog({ id, revoke: true })}
              >
                <Trash2 />
                {t("Revoke")}
              </button>
            )}
          </div>
        ))}
      </div>
      {dialog && (!id || item) && (
        <Drawer
          centered
          close={close}
          title={
            revoke
              ? t("Revoke token")
              : id
                ? t("Resource permissions")
                : t("New token")
          }
        >
          {error && <p role="alert">{serverMessage(error)}</p>}
          {revoke ? (
            <>
              <strong>{id}</strong>
              <p>
                {t(
                  "The current token will stop working for all clients. Continue?",
                )}
              </p>
              <div className="grantButtons">
                <button onClick={close}>{t("Cancel")}</button>
                <button
                  className="confirmRevoke"
                  disabled={locked || !item.issued}
                  onClick={async () => {
                    if (await send("revoke", id)) close();
                  }}
                >
                  <Trash2 />
                  {t("Revoke token")}
                </button>
              </div>
            </>
          ) : (
            <GrantEditor
              titles={titles}
              key={JSON.stringify([id, item])}
              id={id}
              item={item}
              state={state}
              locked={locked}
              send={send}
              close={close}
              revoke={() => setDialog({ id, revoke: true })}
            />
          )}
        </Drawer>
      )}
    </section>
  );
}

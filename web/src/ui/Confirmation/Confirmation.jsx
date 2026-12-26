import React from "react";
import { createPortal } from "react-dom";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

import "./Confirmation.css";

export function Confirmation({ request }) {
  const { question, answer } = request;
  if (!question) return null;
  const { title, targets, label } = question;
  const cancel = () => answer(false);
  return createPortal(
    <Drawer centered title={title} close={cancel}>
      {targets?.length > 0 && (
        <ul className="confirmationTargets">
          {targets.map(({ id, name }) => (
            <li key={id}>
              {name}
              {name !== id && <code>{id}</code>}
            </li>
          ))}
        </ul>
      )}
      <div className="controls confirmation">
        <button onClick={cancel}>{t("common.cancel")}</button>
        <button className="primary" onClick={() => answer(true)}>
          {label}
        </button>
      </div>
    </Drawer>,
    document.body,
  );
}

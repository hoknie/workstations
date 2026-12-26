import React from "react";

import { ConfirmationDialog } from "#ui/ConfirmationDialog";

export function Confirmation({ request, children }) {
  const { question, answer } = request;
  if (!question) return null;
  const { title, targets, label, requiredName } = question;
  return (
    <ConfirmationDialog
      title={title}
      label={label}
      requiredName={requiredName}
      close={() => answer(false)}
      confirm={() => answer(true)}
    >
      {children}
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
    </ConfirmationDialog>
  );
}

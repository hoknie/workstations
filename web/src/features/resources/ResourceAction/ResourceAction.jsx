import React from "react";
import { createPortal } from "react-dom";
import { Play, RotateCw } from "lucide-react";

import { Drawer } from "#ui/Drawer";
import { Spinner } from "#ui/Spinner";

import { useValidChoice } from "#hooks/useValidChoice";

import { t } from "#i18n";

import { Op } from "#model/operations";
import { Control } from "#model/resources";
import { labels } from "#model/status";

export function ResourceAction({
  workspace,
  action,
  targets,
  scope,
  busy,
  inFlight,
  followUp,
  icon: Icon,
  selectedOnly = false,
  children,
  ...button
}) {
  const { data, run } = workspace;
  const disabled = !!inFlight || (workspace.disabled && !followUp);

  const batch = !!scope;
  const restart = action === Op.Restart;
  const names = targets.map((row) => row.name);
  const selected = new Set(names);
  const pending =
    !selectedOnly && (action === Op.Up || restart)
      ? [
          ...new Set(
            targets.flatMap((row) =>
              row.control === Control.Api
                ? []
                : (row.pending_dependencies ?? []),
            ),
          ),
        ].filter((id) => !selected.has(id))
      : [];
  const offerChoice = pending.length > 0;
  const [choice, setChoice] = useValidChoice(
    (choice) =>
      !disabled &&
      offerChoice &&
      choice.profile === data.profile &&
      choice.action === action &&
      choice.names.length === names.length &&
      choice.names.every((id) => selected.has(id)),
  );
  const name = targets.map((row) => row.title || row.name).join(", ");
  function submit(noDeps) {
    setChoice(null);
    if (followUp && action !== Op.Logs) {
      followUp(targets[0], action, {
        noDeps: (restart && !offerChoice) || selectedOnly || noDeps,
      });
      return;
    }
    run(action, names, {
      batch,
      scope,
      noDeps: selectedOnly || noDeps,
      confirmed: offerChoice,
    });
  }
  return (
    <>
      <button
        {...button}
        aria-busy={busy || undefined}
        disabled={busy || !names.length || (disabled && action !== Op.Logs)}
        aria-haspopup={offerChoice ? "dialog" : undefined}
        onClick={() => {
          if (offerChoice) setChoice({ profile: data.profile, action, names });
          else submit();
        }}
      >
        {busy ? <Spinner /> : <Icon />}
        {children}
      </button>
      {choice &&
        createPortal(
          <Drawer
            centered
            title={
              batch
                ? t("common.actionOnTarget", {
                    action: t(labels[action]),
                    target: data.target,
                  })
                : restart
                  ? t("resources.restartName", { name })
                  : t("resources.startName", { name })
            }
            close={() => setChoice(null)}
          >
            {batch && (
              <p>
                <strong>{t("common.selected")}</strong>
                {" - "}
                {name}
              </p>
            )}
            <p>
              <strong>{t("resources.dependenciesNotReady")}</strong>
              {" - "}
              {pending
                .map(
                  (id) =>
                    data.services.find((row) => row.name === id)?.title || id,
                )
                .join(", ")}
            </p>
            <p>
              {batch ? t("operations.noDepsMany") : t("operations.noDepsOne")}
            </p>
            <button
              className="primary"
              disabled={disabled}
              onClick={() => submit(false)}
            >
              {restart ? <RotateCw /> : <Play />}
              {restart
                ? t("resources.restartWithDependencies")
                : t("resources.startWithDependencies")}
            </button>
            <button disabled={disabled} onClick={() => submit(true)}>
              {restart
                ? t("resources.restartWithoutDependencies")
                : t("resources.startWithoutDependencies")}
            </button>
          </Drawer>,
          document.body,
        )}
    </>
  );
}

import React, { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { Play, RotateCw } from "lucide-react";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

import { labels } from "#model/status";

export function ResourceAction({
  workspace,
  action,
  targets,
  batch = false,
  selectedOnly = false,
  children,
  ...button
}) {
  const { data, disabled, run } = workspace;
  const [choice, setChoice] = useState(null);
  const restart = action === "restart";
  const names = targets.map((row) => row.name);
  const selected = new Set(names);
  const pending =
    !selectedOnly && (action === "up" || restart)
      ? [
          ...new Set(
            targets.flatMap((row) =>
              row.control === "api" ? [] : (row.pending_dependencies ?? []),
            ),
          ),
        ].filter((id) => !selected.has(id))
      : [];
  const offerChoice = pending.length > 0;
  const showChoice =
    choice &&
    offerChoice &&
    choice.profile === data.profile &&
    choice.action === action &&
    choice.names.length === names.length &&
    choice.names.every((id) => selected.has(id));
  useEffect(() => {
    if (choice && !showChoice) setChoice(null);
  }, [choice, showChoice]);
  const name = targets.map((row) => row.title || row.name).join(", ");
  function submit(noDeps) {
    setChoice(null);
    run(action, names, {
      batch,
      noDeps: selectedOnly || noDeps,
      confirmed: offerChoice,
    });
  }
  return (
    <>
      <button
        {...button}
        disabled={!names.length || (disabled && action !== "logs")}
        aria-haspopup={offerChoice ? "dialog" : undefined}
        onClick={() => {
          if (offerChoice) setChoice({ profile: data.profile, action, names });
          else submit();
        }}
      >
        {children}
      </button>
      {showChoice &&
        createPortal(
          <Drawer
            centered
            title={
              batch
                ? t("{action} on {target}?", {
                    action: t(labels[action]),
                    target: data.target,
                  })
                : restart
                  ? t("Restart {name}?", { name })
                  : t("Start {name}?", { name })
            }
            close={() => setChoice(null)}
          >
            {batch && (
              <p>
                <strong>{t("Selected")}</strong>
                {" - "}
                {name}
              </p>
            )}
            <p>
              <strong>{t("Dependencies not ready")}</strong>
              {" - "}
              {pending
                .map(
                  (id) =>
                    data.services.find((row) => row.name === id)?.title || id,
                )
                .join(", ")}
            </p>
            <p>
              {batch
                ? t(
                    "Without dependencies, some selected services may fail to start. Check their logs for details.",
                  )
                : t(
                    "Without dependencies, the service may fail to start. Check its logs for details.",
                  )}
            </p>
            <button
              className="primary"
              disabled={disabled}
              onClick={() => submit(false)}
            >
              {restart ? <RotateCw /> : <Play />}
              {restart
                ? t("Restart with dependencies")
                : t("Start with dependencies")}
            </button>
            <button disabled={disabled} onClick={() => submit(true)}>
              {restart
                ? t("Restart without dependencies")
                : t("Start without dependencies")}
            </button>
          </Drawer>,
          document.body,
        )}
    </>
  );
}

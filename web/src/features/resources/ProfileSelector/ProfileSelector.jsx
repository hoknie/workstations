import React from "react";
import { createPortal } from "react-dom";
import { Layers } from "lucide-react";

import { ProfilePicker } from "#features/resources/ProfilePicker";

import { Drawer } from "#ui/Drawer";

import { useValidChoice } from "#hooks/useValidChoice";

import { t } from "#i18n";

import { PermissionAction } from "#model/accessTypes";
import { Op } from "#model/operations";
import { profileName } from "#model/workspace";

export function ProfileSelector({ workspace, apply, disabled = false }) {
  const { data, pending, activeJob, online, refresh } = workspace;

  const restart =
    !data.portalScope || data.allowed.includes(PermissionAction.Switch);
  const applyOnly =
    !data.portalScope || data.allowed.includes(PermissionAction.Profile);
  const [choice, setChoice] = useValidChoice(
    (choice) =>
      (restart || applyOnly) &&
      choice.from === data.profile &&
      online &&
      !activeJob &&
      !pending &&
      !disabled &&
      (choice.to === "" || data.profiles.some(({ id }) => id === choice.to)),
  );
  if (!restart && !applyOnly)
    return apply === undefined ? (
      <span>{profileName(data, data.profile)}</span>
    ) : null;
  function selectProfile(next) {
    if (next === data.profile) return;
    if (data.preview) return refresh(true, next);
    setChoice({ from: data.profile, to: next });
  }
  return (
    <>
      {choice &&
        createPortal(
          <Drawer
            title={t("resources.restartTheStack")}
            close={() => setChoice(null)}
          >
            <p>
              {t("resources.stopManagedResourcesForProfile")}{" "}
              <strong>{profileName(data, choice.from)}</strong>{" "}
              {t("resources.andStartTheStackFor")}{" "}
              <strong>{profileName(data, choice.to)}</strong>.
            </p>
            <button
              className="primary"
              disabled={!restart || !!pending || activeJob || !online}
              onClick={() => {
                setChoice(null);
                workspace.run(Op.Switch, [], { nextProfile: choice.to });
              }}
            >
              {t("resources.stopAndStart")}
            </button>
            <button
              disabled={!applyOnly || !!pending || activeJob || !online}
              onClick={() => {
                setChoice(null);
                refresh(true, choice.to);
              }}
            >
              {t("resources.withoutRestart")}
            </button>
          </Drawer>,
          document.body,
        )}
      {apply !== undefined ? (
        <button
          className="primary"
          disabled={
            disabled ||
            !!pending ||
            activeJob ||
            !online ||
            apply === data.profile
          }
          onClick={() => selectProfile(apply)}
        >
          <Layers />
          {t("resources.applyProfile")}
        </button>
      ) : (
        <ProfilePicker
          profiles={
            data.default_profile
              ? data.profiles
              : [{ id: "", name: t("common.default") }, ...data.profiles]
          }
          value={data.profile}
          active={data.profile}
          defaultId={data.default_profile}
          disabled={disabled || !!pending || activeJob || !online}
          onSelect={selectProfile}
          switcher
        />
      )}
    </>
  );
}

import React, { useState } from "react";
import { createPortal } from "react-dom";
import { Layers } from "lucide-react";

import { ProfilePicker } from "#features/resources/ProfilePicker";

import { Drawer } from "#ui/Drawer";

import { t } from "#i18n";

export function ProfileSelector({ workspace, apply, disabled = false }) {
  const { data, pending, activeJob, online, refresh } = workspace;
  const [choice, setChoice] = useState(null);
  const profileName = (id) =>
    data.profiles.find((p) => p.id === id)?.name || id || t("Default");
  function selectProfile(next) {
    if (next === data.profile) return;
    if (data.preview) return refresh(true, next);
    setChoice({ from: data.profile, to: next });
  }
  return (
    <>
      {choice &&
        choice.from === data.profile &&
        createPortal(
          <Drawer title={t("Restart the stack?")} close={() => setChoice(null)}>
            <p>
              {t("Stop managed resources for profile")}{" "}
              <strong>{profileName(choice.from)}</strong>{" "}
              {t("and start the stack for")}{" "}
              <strong>{profileName(choice.to)}</strong>.
            </p>
            <button
              className="primary"
              disabled={!!pending || activeJob || !online}
              onClick={() => {
                setChoice(null);
                workspace.run("switch", [], { nextProfile: choice.to });
              }}
            >
              {t("Stop and start")}
            </button>
            <button
              disabled={!!pending || activeJob || !online}
              onClick={() => {
                setChoice(null);
                refresh(true, choice.to);
              }}
            >
              {t("Without restart")}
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
          {t("Apply profile")}
        </button>
      ) : (
        <ProfilePicker
          profiles={
            data.default_profile
              ? data.profiles
              : [{ id: "", name: t("Default") }, ...data.profiles]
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

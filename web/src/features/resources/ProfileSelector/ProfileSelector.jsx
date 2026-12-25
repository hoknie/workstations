import React, { useState } from "react";
import { createPortal } from "react-dom";
import { Layers } from "lucide-react";

import { Drawer } from "#ui/Drawer";
import { Select } from "#ui/Select";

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
        <Select
          icon={Layers}
          aria-label={t("Profile")}
          disabled={!!pending || activeJob || !online}
          value={data.profile}
          onChange={(e) => selectProfile(e.target.value)}
        >
          {!data.default_profile && <option value="">{t("Default")}</option>}
          {data.profiles.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name || p.id}
              {p.id === data.default_profile ? " - " + t("Default") : ""}
            </option>
          ))}
        </Select>
      )}
    </>
  );
}

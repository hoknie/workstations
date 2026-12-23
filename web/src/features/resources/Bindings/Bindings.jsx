import React, { useState } from "react";
import { Globe, Pin, RotateCcw, SlidersHorizontal } from "lucide-react";

import { Select } from "#ui/Select";

import { serverMessage, t } from "#i18n";

import { methods } from "#model/workspace";

import "./Bindings.css";

export function Bindings({ data, row, bind, disabled }) {
  const savedScope = row.binding?.scope ?? "";
  const savedControl = row.binding?.control ?? "";
  // Only edited fields belong to the form. Other fields follow live snapshots.
  const [draft, setDraft] = useState({});
  const { scope = savedScope, control = savedControl } = draft;
  const profileScope = data.scopes.find((s) => s.id === row.profile_scope);
  const environment = scope
    ? data.scopes.find((s) => s.id === scope)
    : profileScope;
  const profileControl =
    environment?.type && environment.type !== "local"
      ? "api"
      : row.profile_control;
  const profileLabel = (value) =>
    value ? t("Use profile") + " - " + value : t("Use profile");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState(null);
  const changed = scope !== savedScope || control !== savedControl;
  // A matching save in another tab also resolves the local edit.
  if (draft.scope === savedScope || draft.control === savedControl) {
    setDraft({
      scope: scope === savedScope ? undefined : scope,
      control: control === savedControl ? undefined : control,
    });
  }
  function edit(field, value, saved) {
    setDraft({ ...draft, [field]: value === saved ? undefined : value });
    resetMessage();
  }
  const resetMessage = () => {
    setError("");
    setNotice(null);
  };
  async function save(binding) {
    resetMessage();
    try {
      await bind(row.name, binding);
      setDraft({});
      setNotice(binding);
    } catch (e) {
      setError(e.cause ?? e.message);
    }
  }
  return (
    <section className="binding">
      <h3>
        <Pin />
        {t("Manual binding")}
      </h3>
      <p>
        {data.preview ? t("Bindings apply only to this preview.") + " " : ""}
        {t(
          "This choice overrides the profile. Running processes will continue.",
        )}
      </p>
      <label className="environmentChoices">
        {t("Environment")}
        <Select
          icon={Globe}
          aria-label={t("Environment")}
          disabled={disabled}
          value={scope}
          onChange={(e) => edit("scope", e.target.value, savedScope)}
        >
          <option value="">
            {profileLabel(profileScope?.name || row.profile_scope)}
          </option>
          {data.scopes.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name || s.id}
              {s.read_only || s.type !== "local" ? " - " + t("Read only") : ""}
              {row.scope === s.id ? " - " + t("Current") : ""}
            </option>
          ))}
        </Select>
      </label>
      <label className="bindingControl">
        {t("Control")}
        <Select
          icon={SlidersHorizontal}
          aria-label={t("Control")}
          disabled={disabled}
          value={control}
          onChange={(e) => edit("control", e.target.value, savedControl)}
        >
          <option value="">
            {profileLabel(profileControl && t(methods[profileControl]))}
          </option>
          {row.controls?.map((m) => (
            <option key={m} value={m}>
              {t(methods[m]) || m}
            </option>
          ))}
        </Select>
      </label>
      <div className="controls">
        <button
          className="primary"
          disabled={!changed || disabled}
          onClick={() =>
            save({ ...(scope && { scope }), ...(control && { control }) })
          }
        >
          {t("Apply")}
        </button>
        {row.binding && (
          <button disabled={disabled} onClick={() => save({})}>
            <RotateCcw />
            {t("Reset binding")}
          </button>
        )}
      </div>
      {error && <p role="alert">{serverMessage(error)}</p>}
      {notice &&
        (notice.scope ?? "") === savedScope &&
        (notice.control ?? "") === savedControl && (
          <p role="status">
            {Object.keys(notice).length
              ? t("Binding applied")
              : t("Profile settings restored")}
          </p>
        )}
    </section>
  );
}

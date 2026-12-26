import React, { useState } from "react";
import { Pin, RotateCcw, SlidersHorizontal } from "lucide-react";

import { EnvironmentPicker } from "#features/resources/EnvironmentPicker";

import { Select } from "#ui/Select";

import { serverMessage, t } from "#i18n";

import { Control, ScopeType } from "#model/resources";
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
    environment?.type && environment.type !== ScopeType.Local
      ? Control.Api
      : row.profile_control;
  const profileLabel = (value) =>
    value
      ? t("resources.useProfile") + " - " + value
      : t("resources.useProfile");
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
        {t("common.manualBinding")}
      </h3>
      <p>
        {data.preview
          ? t("resources.bindingsApplyOnlyToThisPreview") + " "
          : ""}
        {t("profiles.overrideHint")}
      </p>
      <div className="environmentChoices">
        {t("common.environment")}
        <EnvironmentPicker
          data={data}
          bindingRow={row}
          profileLabel={profileLabel(profileScope?.name || row.profile_scope)}
          value={scope}
          disabled={disabled}
          onSelect={(next) => edit("scope", next, savedScope)}
        />
      </div>
      <label className="bindingControl">
        {t("common.control")}
        <Select
          icon={SlidersHorizontal}
          aria-label={t("common.control")}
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
          {t("resources.apply")}
        </button>
        {row.binding && (
          <button disabled={disabled} onClick={() => save({})}>
            <RotateCcw />
            {t("resources.resetBinding")}
          </button>
        )}
      </div>
      {error && <p role="alert">{serverMessage(error)}</p>}
      {notice &&
        (notice.scope ?? "") === savedScope &&
        (notice.control ?? "") === savedControl && (
          <p role="status">
            {Object.keys(notice).length
              ? t("resources.bindingApplied")
              : t("resources.profileSettingsRestored")}
          </p>
        )}
    </section>
  );
}

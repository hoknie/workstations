import React from "react";
import { Layers } from "lucide-react";

import { SearchPicker } from "#ui/SearchPicker";

import { t } from "#i18n";

import "./ProfilePicker.css";

export function ProfilePicker({
  profiles,
  value,
  active,
  defaultId,
  onSelect,
  disabled,
  switcher = false,
}) {
  return (
    <SearchPicker
      items={profiles}
      value={value}
      onSelect={onSelect}
      disabled={disabled}
      icon={switcher ? Layers : undefined}
      label={switcher ? t("Profile") : t("Profiles")}
      searchLabel={t("Search by profile name or ID")}
      className={switcher ? "profilePreview profileSwitcher" : "profilePreview"}
      triggerClass="profileTrigger"
      formatValue={({ name, id }) => (
        <>
          {name || id}
          {!switcher && name && id && name !== id ? " (" + id + ")" : ""}
          {!switcher && id === active ? " - " + t("Active profile") : ""}
          {id && id === defaultId ? " - " + t("Default") : ""}
        </>
      )}
      renderMeta={({ id }) => (
        <>
          {id === active && <small>{t("Active profile")}</small>}
          {id && id === defaultId && <small>{t("Default")}</small>}
        </>
      )}
    />
  );
}

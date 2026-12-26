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
      label={switcher ? t("common.profile") : t("common.profiles")}
      searchLabel={t("resources.searchByProfileNameOrId")}
      className={switcher ? "profilePreview profileSwitcher" : "profilePreview"}
      triggerClass="profileTrigger"
      formatValue={({ name, id }) => (
        <>
          {name || id}
          {!switcher && name && id && name !== id ? " (" + id + ")" : ""}
          {!switcher && id === active ? " - " + t("common.activeProfile") : ""}
          {!switcher && id && id === defaultId
            ? " - " + t("common.default")
            : ""}
        </>
      )}
      renderMeta={({ id }) => (
        <>
          {id === active && <small>{t("common.activeProfile")}</small>}
          {id && id === defaultId && <small>{t("common.default")}</small>}
        </>
      )}
    />
  );
}

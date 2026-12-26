import React from "react";

import { Select } from "#ui/Select";

import { languages, locale, switchLanguage, t } from "#i18n";

import "./LanguageSelector.css";

export function LanguageSelector() {
  return (
    <Select
      fieldClassName="languageField"
      className="language"
      aria-label={t("common.language")}
      value={locale}
      onChange={(event) => switchLanguage(event.target.value)}
    >
      {Object.entries(languages).map(([code, name]) => (
        <option key={code} lang={code} value={code}>
          {name}
        </option>
      ))}
    </Select>
  );
}

import React, { useContext } from "react";
import { Monitor, Moon, Sun } from "lucide-react";

import { Select } from "#ui/Select";
import { ThemeContext } from "#ui/ThemeProvider";

import { t } from "#i18n";

import { Theme } from "#model/appearance";

import "./ThemeSelector.css";

const icons = {
  [Theme.System]: Monitor,
  [Theme.Light]: Sun,
  [Theme.Dark]: Moon,
};

export function ThemeSelector() {
  const { theme, chooseTheme } = useContext(ThemeContext);
  const labels = {
    [Theme.System]: t("common.system"),
    [Theme.Light]: t("common.light"),
    [Theme.Dark]: t("common.dark"),
  };
  return (
    <Select
      icon={icons[theme]}
      fieldClassName="themeField"
      aria-label={t("common.theme")}
      title={t("common.themeMode", { mode: labels[theme] })}
      value={theme}
      onChange={(event) => chooseTheme(event.target.value)}
    >
      {Object.entries(labels).map(([value, label]) => (
        <option key={value} value={value}>
          {label}
        </option>
      ))}
    </Select>
  );
}

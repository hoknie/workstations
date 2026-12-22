import React, { useContext } from "react";
import { Monitor, Moon, Sun } from "lucide-react";

import { Select } from "#ui/Select";
import { ThemeContext } from "#ui/ThemeProvider";

import { t } from "#i18n";

import "./ThemeSelector.css";

const icons = { system: Monitor, light: Sun, dark: Moon };

export function ThemeSelector() {
  const { theme, chooseTheme } = useContext(ThemeContext);
  const labels = { system: t("System"), light: t("Light"), dark: t("Dark") };
  return (
    <Select
      icon={icons[theme]}
      fieldClassName="themeField"
      aria-label={t("Theme")}
      title={t("Theme - {mode}", { mode: labels[theme] })}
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

import React from "react";

import { LanguageSelector } from "#ui/LanguageSelector";
import { ThemeSelector } from "#ui/ThemeSelector";

export function AppearanceControls() {
  return (
    <>
      <LanguageSelector />
      <ThemeSelector />
    </>
  );
}

import React from "react";
import { createRoot } from "react-dom/client";

import { PortalSession } from "#portal/PortalSession";

import { ThemeProvider } from "#ui/ThemeProvider";

import { credentials } from "#api/portal";

createRoot(document.getElementById("root")).render(
  <ThemeProvider>
    <PortalSession credentials={credentials()} />
  </ThemeProvider>,
);

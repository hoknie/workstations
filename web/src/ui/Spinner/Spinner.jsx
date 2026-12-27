import React from "react";
import { LoaderCircle } from "lucide-react";

import "./Spinner.css";

export function Spinner() {
  return <LoaderCircle className="uiSpinner" aria-hidden="true" />;
}

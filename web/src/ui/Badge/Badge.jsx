import React from "react";

import { Spinner } from "#ui/Spinner";

import "./Badge.css";

export function Badge({ tone, title, busy, children }) {
  return (
    <span className={"badge " + tone} title={title}>
      {busy ? <Spinner /> : <i />}
      {children}
    </span>
  );
}

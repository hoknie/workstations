import React from "react";
import { Inbox } from "lucide-react";

import "./EmptyState.css";

export function EmptyState({ icon: Icon = Inbox, children }) {
  return (
    <div className="emptyState">
      <Icon aria-hidden="true" />
      {children}
    </div>
  );
}

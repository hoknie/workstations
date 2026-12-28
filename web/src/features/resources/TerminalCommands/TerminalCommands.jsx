import React, { useState } from "react";
import { ScrollText, SquareTerminal } from "lucide-react";

import { CommandDialog } from "#features/resources/CommandDialog";

import { t } from "#i18n";

import { Op } from "#model/operations";
import { Control } from "#model/resources";
import { active } from "#model/status";
import { can } from "#model/workspace";

import "./TerminalCommands.css";

export function TerminalCommands({ row, workspace, full }) {
  const [selected, select] = useState(null);
  const disabled = !workspace.online || !!workspace.activeJob;
  function trigger(action, label, Icon) {
    const title = label + " - " + (row.title || row.name);
    return (
      <button
        type="button"
        className={full ? "terminalCommand" : "icon terminalCommand"}
        title={title}
        aria-label={title}
        disabled={disabled}
        onClick={() => select(action)}
      >
        <Icon />
        {full && label}
      </button>
    );
  }
  const logs = can(row, Op.Logs);
  const shell = row.control === Control.Compose && !row.readonly && active(row);
  if (!logs && !shell) return null;
  return (
    <div className="terminalCommands">
      {logs && trigger(Op.Logs, t("resources.logCommand"), ScrollText)}
      {shell && trigger(Op.Exec, t("resources.containerShell"), SquareTerminal)}
      {!disabled &&
        (selected === Op.Logs ? logs : selected === Op.Exec && shell) && (
          <CommandDialog
            workspace={workspace}
            row={row}
            action={selected}
            close={() => select(null)}
          />
        )}
    </div>
  );
}

import React from "react";

import { BulkOperations } from "#features/portal/BulkOperations";
import { CommandPalette } from "#features/portal/CommandPalette";
import { Notifications } from "#features/portal/Notifications";
import { PortalConfig } from "#features/portal/PortalConfig";
import { WorkspaceAgent } from "#features/portal/WorkspaceAgent";
import { WorkspaceForm } from "#features/portal/WorkspaceForm";
import { WorkspaceOptions } from "#features/portal/WorkspaceOptions";
import { WorkspaceRemoval } from "#features/portal/WorkspaceRemoval";

import { DrawerKind } from "#model/portalTypes";

export function PortalDrawers({ drawer, ctx, close }) {
  const { entry } = drawer;
  switch (drawer.type) {
    case DrawerKind.Palette:
      return <CommandPalette ctx={ctx} close={close} />;
    case DrawerKind.Notifications:
      return <Notifications ctx={ctx} close={close} />;
    case DrawerKind.Edit:
      return <WorkspaceForm ctx={ctx} close={close} entry={entry} />;
    case DrawerKind.Remove:
      return <WorkspaceRemoval ctx={ctx} close={close} entry={entry} />;
    case DrawerKind.Bulk:
      return <BulkOperations ctx={ctx} close={close} drawer={drawer} />;
    case DrawerKind.Agent:
      return <WorkspaceAgent ctx={ctx} close={close} drawer={drawer} />;
    case DrawerKind.Config:
      return (
        <PortalConfig
          ctx={ctx}
          close={close}
          workspace={entry.id}
          title={entry.name}
        />
      );
    case DrawerKind.Options:
      return <WorkspaceOptions ctx={ctx} close={close} drawer={drawer} />;
    default:
      return null;
  }
}

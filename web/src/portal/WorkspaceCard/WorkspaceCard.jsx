import React from "react";
import { Box, Ellipsis, Layers, Link2, Star } from "lucide-react";

import { iconFor } from "#features/resources/icons";

import { t } from "#i18n";

import { Tone } from "#model/appearance";
import { Op } from "#model/operations";
import { actionName, date } from "#model/portal";
import { DrawerKind, Risk } from "#model/portalTypes";
import { mutable } from "#model/workspace";

export function WorkspaceCard({ entry: e, ctx, compact = false, selection }) {
  const organization =
    e.organization || ctx.me.organization || t("common.personal");
  const starred = !!ctx.prefs.favorites?.includes(e.id);
  const unavailable = e.offline;
  const Icon = iconFor(e.icon, Box);
  return (
    <article className={"pt-card uiCard" + (compact ? " pt-list" : "")}>
      <div className="pt-card-title">
        {selection && (
          <input
            type="checkbox"
            aria-label={e.name}
            checked={selection.ids.includes(e.id)}
            onChange={() => selection.toggle(e.id)}
            disabled={unavailable || !e.data}
          />
        )}
        <b
          className="pt-symbol"
          style={
            /^#[a-f0-9]{6}$/i.test(e.color) ? { color: e.color } : undefined
          }
        >
          <Icon />
        </b>
        <button className="pt-open" onClick={() => ctx.open(e.id)}>
          <strong>{e.name}</strong>
          <small>
            {organization}
            {e.owner &&
            e.owner !== e.name &&
            e.owner !== organization &&
            e.owner !== "Personal"
              ? " · " + e.owner
              : ""}
          </small>
        </button>
        <button
          className="icon"
          aria-pressed={starred}
          title={t("portal.favorite")}
          aria-label={t("portal.favorite")}
          onClick={() => ctx.favorite(e.id)}
        >
          <Star fill={starred ? "currentColor" : "none"} />
        </button>
        <button
          className="icon"
          title={t("portal.workspaceOptions")}
          aria-label={t("portal.workspaceOptions")}
          aria-haspopup="dialog"
          onClick={(event) =>
            ctx.show({
              type: DrawerKind.Options,
              entry: e,
              anchor: event.currentTarget,
            })
          }
        >
          <Ellipsis />
        </button>
      </div>
      {e.description && !compact && <p>{e.description}</p>}
      <div className="pt-status">
        <span
          className={
            "phase " +
            (unavailable
              ? Tone.Red
              : !e.updated
                ? Tone.Gray
                : e.problems
                  ? Tone.Orange
                  : Tone.Green)
          }
        >
          <i />
          {unavailable
            ? t("state.offline")
            : !e.updated
              ? t(e.data ? "state.unreported" : "portal.connecting")
              : e.problems
                ? t("common.problems")
                : t("state.online")}
        </span>
        {e.agent && (
          <small title={e.agent.url}>
            <Link2 />
            {t("portal.teamStatus", {
              status: e.agent.online
                ? t("portal.connected")
                : e.agent.stopped
                  ? t("state.offline")
                  : t("portal.connecting"),
            })}
          </small>
        )}
        {e.environment && (
          <span
            className={e.criticality === Risk.High ? "phase red" : "phase gray"}
          >
            {e.environment}
          </span>
        )}
        {e.data && (
          <small>
            <Layers />
            {e.data.profile || t("common.default")}
          </small>
        )}
      </div>
      <div className="pt-counts">
        {e.updated ? (
          <>
            <b>{e.running}</b>
            {t("state.running")}
            <b>{e.stopped}</b>
            {t("state.stopped")}
            <b>{e.problems}</b>
            {t("common.problems")}
          </>
        ) : (
          <small>{t("portal.noStatusYet")}</small>
        )}
      </div>
      {(e.data || e.updated) && (
        <div className="pt-card-foot">
          <small>
            {unavailable
              ? t("common.updatedAt")
              : e.operation
                ? actionName(e.operation.status) +
                  " · " +
                  actionName(e.operation.action)
                : e.services.some(mutable) ||
                    e.data?.allowed?.some((v) =>
                      [Op.Start, Op.Stop, Op.Restart].includes(v),
                    )
                  ? t("portal.canControlServices")
                  : t("common.readOnly")}
          </small>
          {e.updated && <small>{date(e.updated)}</small>}
        </div>
      )}
    </article>
  );
}

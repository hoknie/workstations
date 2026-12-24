import React from "react";
import {
  Boxes,
  Check,
  ChevronRight,
  Filter,
  Globe,
  LayoutGrid,
  Monitor,
  Server,
  Tag,
} from "lucide-react";

import { iconFor } from "#features/resources/icons";
import { ProfileSelector } from "#features/resources/ProfileSelector";

import { t } from "#i18n";

import { groups } from "#model/workspace";

import "./Sidebar.css";

export function Sidebar({ workspace, selection, choices }) {
  const { data } = workspace;
  const { group, scope, picks, pick, menu, setMenu, reset, setScope } =
    selection;
  const all = data.services;
  const navItem = (Icon, label, num, pressed, select) => (
    <button aria-pressed={pressed} onClick={select}>
      <Icon />
      <span>{label}</span>
      <small>{num}</small>
    </button>
  );
  const choice = ({ key, name, icon, color, count }) => {
    const Icon = iconFor(icon, Tag);
    const on = picks.includes(key);
    return (
      <button key={key} aria-pressed={on} onClick={() => pick(key)}>
        {color ? (
          <span className="tagDot" style={{ backgroundColor: color }} />
        ) : key.startsWith("resource:") ? (
          <span className="pickBox">{on && <Check />}</span>
        ) : (
          <Icon />
        )}
        <span>{name || t("All resources")}</span>
        {count != null && <small>{count}</small>}
        {on && count != null && <Check />}
      </button>
    );
  };
  const shared = choices.filter((item) => !item.kind);
  return (
    <>
      <nav>
        <label className="profile">
          {t("Profile")}
          <ProfileSelector workspace={workspace} />
        </label>
        <button
          className="mobile"
          aria-expanded={menu}
          onClick={() => setMenu(!menu)}
        >
          <Filter />
          {t("Filters")}
        </button>
        <div className={"navbody " + (menu ? "open" : "")}>
          {navItem(
            LayoutGrid,
            t("All resources"),
            all.length,
            !group && !scope && !picks.length,
            reset,
          )}
          {!!shared.length && (
            <>
              <h3>{t("Groups")}</h3>
              {shared.map(choice)}
            </>
          )}
          <h3>{t("Resources")}</h3>
          {Object.entries(groups).map(([kind, title]) => {
            const options = choices.filter((item) => item.kind === kind);
            const Icon = kind === "app" ? Boxes : Server;
            const count = options.filter((o) => picks.includes(o.key)).length;
            return (
              <details key={kind}>
                <summary>
                  <Icon />
                  <span>{t(title)}</span>
                  <small>
                    {count ? count + " / " : ""}
                    {options[0]?.count || 0}
                  </small>
                  <ChevronRight />
                </summary>
                <div className="sub">{options.map(choice)}</div>
              </details>
            );
          })}
          {!!data.scopes?.length && <h3>{t("Environments")}</h3>}
          {data.scopes?.map((s) => (
            <React.Fragment key={s.id}>
              {navItem(
                s.type === "local"
                  ? Monitor
                  : s.type === "workstation"
                    ? Server
                    : Globe,
                s.name || s.id,
                all.filter((r) => r.scope === s.id).length,
                scope === s.id,
                () => setScope(scope === s.id ? "" : s.id),
              )}
            </React.Fragment>
          ))}
        </div>
      </nav>
    </>
  );
}

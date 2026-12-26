import React from "react";
import {
  Boxes,
  Check,
  ChevronRight,
  Filter,
  LayoutGrid,
  Server,
  Tag,
} from "lucide-react";

import { EnvironmentPicker } from "#features/resources/EnvironmentPicker";
import { iconFor } from "#features/resources/icons";
import { ProfileSelector } from "#features/resources/ProfileSelector";

import { t } from "#i18n";

import { ResourceKind } from "#model/resources";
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
      <button
        key={key}
        aria-pressed={on}
        disabled={!on && count === 0}
        onClick={() => pick(key)}
      >
        {color ? (
          <span className="tagDot" style={{ backgroundColor: color }} />
        ) : (
          <Icon />
        )}
        <span>{name || t("common.allResources")}</span>
        {count != null && <small>{count}</small>}
        {on && count != null && <Check />}
      </button>
    );
  };
  const shared = choices.filter((item) => !item.kind);
  return (
    <>
      <nav className="uiNav">
        <div className="profile">
          {t("common.profile")}
          <ProfileSelector workspace={workspace} />
        </div>
        <button
          className="mobile"
          aria-expanded={menu}
          onClick={() => setMenu(!menu)}
        >
          <Filter />
          {t("resources.filters")}
        </button>
        <div className={"navbody " + (menu ? "open" : "")}>
          {navItem(
            LayoutGrid,
            t("common.allResources"),
            all.length,
            !group && !scope && !picks.length,
            reset,
          )}
          {!!shared.length && (
            <>
              <h3>{t("common.groups")}</h3>
              {shared.map(choice)}
            </>
          )}
          <h3>{t("common.resources")}</h3>
          {Object.entries(groups).map(([kind, title]) => {
            const options = choices.filter((item) => item.kind === kind);
            const Icon = kind === ResourceKind.App ? Boxes : Server;
            const count = options.filter((o) => picks.includes(o.key)).length;
            return (
              <details className="uiDisclosure" key={kind}>
                <summary>
                  <Icon />
                  <span>{t(title)}</span>
                  <small>
                    {count ? count + " / " : ""}
                    {options[0]?.count || 0}
                  </small>
                  <ChevronRight className="disclosureArrow" />
                </summary>
                <div className="sub">{options.map(choice)}</div>
              </details>
            );
          })}
          {!!data.scopes?.length && (
            <>
              <h3>{t("resources.environments")}</h3>
              <EnvironmentPicker
                data={data}
                value={scope}
                onSelect={setScope}
              />
            </>
          )}
        </div>
      </nav>
    </>
  );
}

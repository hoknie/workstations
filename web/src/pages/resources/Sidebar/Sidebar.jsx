import React from "react";
import {
  Boxes,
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

import { groups, tagMenu } from "#model/workspace";

import "./Sidebar.css";

export function Sidebar({ workspace, selection }) {
  const { data } = workspace;
  const { group, scope, tag, tags, menu, setMenu, go, reset, setScope } =
    selection;
  const all = data.services;
  const navItem = (Icon, label, num, pressed, select) => (
    <button aria-pressed={pressed} onClick={select}>
      <Icon />
      <span>{label}</span>
      <small>{num}</small>
    </button>
  );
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
          {t("Filters")} {tags.length > 0 && <small>{tags.length}</small>}
        </button>
        <div className={"navbody " + (menu ? "open" : "")}>
          {navItem(
            LayoutGrid,
            t("All resources"),
            all.length,
            !group && !scope && !tags.length,
            () => go(),
          )}
          {Object.entries(groups).map(([kind, title]) => (
            <section key={kind}>
              {navItem(
                kind === "app" ? Boxes : Server,
                t(title),
                all.filter((s) => s.kind === kind).length,
                group === kind && !tag,
                () => go(kind),
              )}
              <div className="sub">
                {tagMenu(data, kind).map((t) => (
                  <React.Fragment key={t.id}>
                    {navItem(
                      iconFor(t.icon, Tag),
                      t.name,
                      t.count,
                      group === kind && tag === t.id,
                      () => go(kind, t.id),
                    )}
                  </React.Fragment>
                ))}
              </div>
            </section>
          ))}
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
                () => {
                  reset();
                  setScope(s.id);
                },
              )}
            </React.Fragment>
          ))}
        </div>
      </nav>
    </>
  );
}

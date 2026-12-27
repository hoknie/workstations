import React, { useState } from "react";
import { Box } from "lucide-react";

import { iconFor, iconNames } from "#features/resources/icons";

import { MultiPicker } from "#ui/MultiPicker";
import { SearchPicker } from "#ui/SearchPicker";
import { Select } from "#ui/Select";

import { t } from "#i18n";

import { Risk } from "#model/portalTypes";

function suggestions(entries, key, defaults = []) {
  const values = entries.flatMap((entry) => entry[key] || []);
  return [...new Set([...values, ...defaults])]
    .filter(Boolean)
    .map((id) => ({ id }));
}

export function WorkspaceFields({
  ctx,
  entry,
  reverse,
  capabilities,
  changeCapabilities,
  markDirty,
}) {
  const [icon, setIcon] = useState(entry?.icon || "");
  const [color, setColor] = useState(entry?.color || "");
  const [metadata, setMetadata] = useState({
    owner: entry?.owner || "",
    environment: entry?.environment || "",
    platform: entry?.platform || "",
  });
  const fields = [
    ["owner", t("common.owner"), [ctx.me.name]],
    [
      "environment",
      t("common.environment"),
      ["local", "dev", "staging", "production"],
    ],
    [
      "platform",
      t("portal.platform"),
      ["Linux", "macOS", "Windows", "Docker", "Kubernetes"],
    ],
  ];
  const custom = t("portal.useThisValue");
  return (
    <>
      <div className="uiFields">
        <label className="uiField">
          {t("common.name")}
          <input
            name="name"
            required
            maxLength={reverse ? 120 : undefined}
            defaultValue={entry?.name}
          />
        </label>
        <label className="uiField">
          {t("portal.description")}
          <input name="description" defaultValue={entry?.description} />
        </label>
        {fields.map(([key, label, defaults]) => (
          <div key={key} className="uiField">
            <span>{label}</span>
            <input type="hidden" name={key} value={metadata[key]} />
            <SearchPicker
              label={label}
              placeholder={label}
              searchLabel={t("portal.searchOrEnterAValue")}
              items={[
                { id: "", name: t("portal.notSpecified") },
                ...suggestions(ctx.entries, key, defaults),
              ]}
              value={metadata[key]}
              allowCustom
              customLabel={custom}
              onSelect={(id) => {
                markDirty();
                setMetadata({ ...metadata, [key]: id });
              }}
            />
          </div>
        ))}
        <label className="uiField">
          {t("portal.risk")}
          <Select
            name="criticality"
            defaultValue={entry?.criticality || Risk.Low}
          >
            <option value={Risk.Low}>{t("portal.low")}</option>
            <option value={Risk.Medium}>{t("portal.medium")}</option>
            <option value={Risk.High}>{t("portal.high")}</option>
          </Select>
        </label>
        {!reverse && (
          <>
            <label className="uiField">
              {t("portal.icon")}
              <Select
                name="icon"
                icon={iconFor(icon, Box)}
                value={icon}
                onChange={(e) => setIcon(e.target.value)}
              >
                <option value="">{t("common.default")}</option>
                {icon && !iconNames.includes(icon) && (
                  <option value={icon}>{icon}</option>
                )}
                {iconNames.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </Select>
            </label>
            <div className="uiField">
              <span>{t("portal.color")}</span>
              <div className="workspaceColor">
                <input
                  type="color"
                  aria-label={t("portal.chooseColor")}
                  value={/^#[a-f0-9]{6}$/i.test(color) ? color : "#4e49cd"}
                  onChange={(e) => {
                    markDirty();
                    setColor(e.target.value);
                  }}
                />
                <input
                  aria-label={t("portal.color")}
                  name="color"
                  placeholder={t("common.default")}
                  pattern="#[a-fA-F0-9]{6}"
                  title={t("portal.colorHint")}
                  value={color}
                  onChange={(e) => {
                    markDirty();
                    setColor(e.target.value);
                  }}
                />
              </div>
            </div>
          </>
        )}
      </div>
      {!reverse && (
        <MultiPicker
          label={t("portal.capabilities")}
          items={suggestions(ctx.entries, "capabilities", [
            "logs",
            "metrics",
            "docker",
            "ssh",
          ])}
          values={capabilities}
          onChange={changeCapabilities}
          allowCustom
          customLabel={custom}
        />
      )}
    </>
  );
}

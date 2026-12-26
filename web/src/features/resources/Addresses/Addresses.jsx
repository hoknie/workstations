import React from "react";
import { Link2 } from "lucide-react";

import { Address } from "#features/resources/Address";

import { t } from "#i18n";

import "./Addresses.css";

export function Addresses({ title, values, ports = [] }) {
  const entries = Object.entries(values || {});
  const extra = ports.filter(
    (port) =>
      !entries.some(([, value]) => {
        const authority = String(value)
          .replace(/^\w+:\/\//, "")
          .split(/[/?#]/)[0];
        return authority === String(port) || authority.endsWith(":" + port);
      }),
  );
  if (!entries.length && !extra.length) return null;
  return (
    <section>
      <h3>
        <Link2 />
        {title}
      </h3>
      {entries.map(([name, value]) => (
        <div className="endpoint" key={name}>
          {!Array.isArray(values) && <strong>{name}</strong>}
          <Address name={name} value={value} />
        </div>
      ))}
      {!!extra.length && (
        <div className="endpoint">
          <strong>{t("common.ports")}</strong>
          <code>{extra.join(", ")}</code>
        </div>
      )}
    </section>
  );
}

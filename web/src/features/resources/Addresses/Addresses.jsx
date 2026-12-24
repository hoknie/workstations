import React from "react";
import { Link2 } from "lucide-react";

import { Address } from "#features/resources/Address";

import "./Addresses.css";

export function Addresses({ title, values }) {
  const entries = Object.entries(values || {});
  if (!entries.length) return null;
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
    </section>
  );
}

import React from "react";
import { ChevronRight } from "lucide-react";

import { ResourceBadge } from "#features/resources/ResourceBadge";

import "./RelatedResource.css";

export function RelatedResource({ resource, inspect, children }) {
  const { name, title } = resource;
  return (
    <button
      type="button"
      className="link relatedResource"
      title={name}
      onClick={() => inspect(name)}
    >
      <span>
        {title || name.replace(/^i:/, "")}
        {children}
      </span>
      <ResourceBadge s={resource} />
      <ChevronRight />
    </button>
  );
}

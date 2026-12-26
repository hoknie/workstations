import React from "react";

import { Select } from "#ui/Select";

import "./SectionNavigation.css";

export function SectionNavigation({
  sections,
  current,
  label,
  onSelect,
  buttonsClassName,
  pickerClassName,
  placeholder = false,
}) {
  const icon = sections.find((section) => section.id === current)?.icon;
  const buttons = sections.map(({ id, label, icon: Icon }) => (
    <button
      type="button"
      key={id}
      aria-current={current === id ? "page" : undefined}
      onClick={() => onSelect(id)}
    >
      <Icon />
      {label}
    </button>
  ));
  return (
    <>
      {buttonsClassName ? (
        <div className={buttonsClassName} role="group" aria-label={label}>
          {buttons}
        </div>
      ) : (
        buttons
      )}
      <Select
        fieldClassName={pickerClassName}
        icon={icon}
        aria-label={label}
        value={placeholder ? "" : current}
        onChange={(event) => onSelect(event.target.value)}
      >
        {placeholder && (
          <option value="" disabled>
            {label}
          </option>
        )}
        {sections.map(({ id, label }) => (
          <option key={id} value={id}>
            {label}
          </option>
        ))}
      </Select>
    </>
  );
}

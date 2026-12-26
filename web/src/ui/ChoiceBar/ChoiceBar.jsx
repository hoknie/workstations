import React, { useId } from "react";

import "./ChoiceBar.css";

export function ChoiceBar({ label, choices, value, onChange }) {
  const name = useId();
  return (
    <div className="choiceBar" role="radiogroup" aria-label={label}>
      {choices.map(({ id, title, icon: Icon, tone }) => (
        <label key={id} className={tone} title={title}>
          <input
            type="radio"
            name={name}
            value={id}
            checked={id === value}
            onChange={() => onChange(id)}
          />
          <Icon aria-hidden="true" />
          <span>{title}</span>
        </label>
      ))}
    </div>
  );
}

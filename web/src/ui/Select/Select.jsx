import React, { Children } from "react";
import { ChevronDown } from "lucide-react";

import "./Select.css";

export function Select({
  icon: Icon,
  fieldClassName = "",
  children,
  ...props
}) {
  const options = Children.toArray(children);
  const selected =
    options.find((option) => option.props.value === props.value) ?? options[0];
  const label = Children.toArray(selected?.props.children).join("");
  return (
    <span className={("selectField " + fieldClassName).trim()}>
      {Icon && <Icon aria-hidden="true" />}
      <select title={label} {...props}>
        {children}
      </select>
      <span
        className="selectValue"
        aria-hidden="true"
        lang={selected?.props.lang}
      >
        {label}
      </span>
      <ChevronDown aria-hidden="true" />
    </span>
  );
}

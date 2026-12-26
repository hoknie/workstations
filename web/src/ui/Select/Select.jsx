import React, { Children, useState } from "react";
import { ChevronDown } from "lucide-react";

import "./Select.css";

export function Select({
  icon: Icon,
  fieldClassName = "",
  children,
  ...props
}) {
  const [local, setLocal] = useState(props.defaultValue);
  const value = props.value ?? local;
  const options = Children.toArray(children);
  const selected =
    options.find(
      (option) =>
        String(option.props.value ?? option.props.children) === String(value),
    ) ?? options[0];
  const label = Children.toArray(selected?.props.children).join("");
  return (
    <span className={("selectField " + fieldClassName).trim()}>
      {Icon && <Icon aria-hidden="true" />}
      <select
        title={label}
        {...props}
        onChange={(event) => {
          if (props.value === undefined) setLocal(event.target.value);
          props.onChange?.(event);
        }}
      >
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

import React from "react";
import { Search } from "lucide-react";

import "./SearchField.css";

export function SearchField({ placeholder, children, ...input }) {
  return (
    <label className="search">
      <Search />
      <input
        type="search"
        aria-label={placeholder}
        placeholder={placeholder}
        {...input}
      />
      {children}
    </label>
  );
}

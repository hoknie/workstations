import js from "@eslint/js";
import stylistic from "@stylistic/eslint-plugin";
import sort from "eslint-plugin-simple-import-sort";
import globals from "globals";

import importPaths from "./tooling/import-paths.mjs";
import uiText from "./tooling/ui-text.mjs";

const layers = [
  "portal",
  "app",
  "pages",
  "features",
  "ui",
  "hooks",
  "i18n",
  "model",
  "api",
];
const groups = [
  ["^node:", "^react(?:-dom)?(?:/|$)", "^@?\\w"],
  ...layers.map((layer) => [`^#${layer}(?:/|$)`]),
  ["^\\."],
  // Side-effect imports have a NUL prefix. Preserve CSS order within each group.
  ["^\\u0000(?![.#]).*\\.css$", "^\\u0000#.*\\.css$", "^\\u0000\\..*\\.css$"],
];

export default [
  { ignores: ["dist/**"] },
  {
    files: ["**/*.{jsx,mjs}"],
    languageOptions: {
      parserOptions: { ecmaFeatures: { jsx: true } },
    },
    plugins: { "simple-import-sort": sort, "@stylistic": stylistic },
    rules: {
      ...js.configs.recommended.rules,
      "simple-import-sort/imports": ["error", { groups }],
      "@stylistic/padding-line-between-statements": [
        "error",
        { blankLine: "always", prev: "import", next: "*" },
        { blankLine: "any", prev: "import", next: "import" },
      ],
    },
  },
  {
    files: ["src/**/*.{jsx,mjs}", "tests/**/*.mjs"],
    plugins: {
      workstation: {
        rules: { "import-paths": importPaths, "ui-text": uiText },
      },
    },
    rules: { "workstation/import-paths": "error" },
  },
  {
    files: ["src/**/*.{jsx,mjs}"],
    languageOptions: { globals: globals.browser },
    rules: { "workstation/ui-text": "error" },
  },
  {
    files: ["src/**/*.jsx"],
    // The classic JSX transform emits React.createElement calls.
    rules: {
      "no-unused-vars": [
        "error",
        { varsIgnorePattern: "^React$", ignoreRestSiblings: true },
      ],
    },
  },
  {
    files: ["tests/**/*.mjs", "tooling/**/*.mjs", "eslint.config.mjs"],
    languageOptions: { globals: globals.node },
  },
];

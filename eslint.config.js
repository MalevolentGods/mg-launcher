import js from "@eslint/js";
import tseslint from "typescript-eslint";
import globals from "globals";

export default [
  {
    ignores: [
      "**/node_modules/**",
      "**/dist/**",
      "**/build/**",
      "**/coverage/**",
      "**/*.min.js",
      "**/target/**",
      "src-tauri/gen/**",
      ".tools/**",
      "tools/cargo/**",
      "tools/rustup/**",
      "tools/node-v*/**",
      ".specify/**",
      ".agents/**",
      "artifacts/**",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  { languageOptions: { globals: { ...globals.browser, ...globals.node } } },
];

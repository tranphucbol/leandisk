import js from "@eslint/js";
import prettier from "eslint-config-prettier";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

/** The window's code: one tsconfig, type-aware rules. */
const TYPED_FILES = ["src/**/*.{ts,tsx}"];
/** Node-side configs and scripts that no type-aware tsconfig describes: linted, but not type-aware. */
const SCRIPT_FILES = ["**/*.{js,mjs,cjs}", "vite.config.ts"];
/**
 * The window has no Node and no file system of its own: everything it knows of the disk arrives
 * through the commands and events `src/api.ts` wraps.
 */
const WINDOW_FENCE_IMPORTS = ["node:*"];
const WINDOW_FENCE_RULE = "The window runs in a webview. Reach the disk through src/api.ts.";

export default tseslint.config(
  {
    // Rust, its build output, the built page, and the designer's mockups (design/ builds its own).
    ignores: ["**/node_modules/**", "dist/**", "src-tauri/**", "design/**", "docs/**"],
  },
  js.configs.recommended,
  {
    files: SCRIPT_FILES,
    extends: [...tseslint.configs.recommended],
    languageOptions: { globals: globals.node },
  },
  {
    files: TYPED_FILES,
    extends: [...tseslint.configs.recommendedTypeChecked, reactHooks.configs.flat["recommended-latest"]],
    languageOptions: {
      globals: globals.browser,
      parserOptions: {
        project: ["tsconfig.json"],
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      "@typescript-eslint/consistent-type-imports": ["error", { fixStyle: "inline-type-imports" }],
      "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }],
      // A stale closure over scan state is a bug that only shows up when events race the reply.
      "react-hooks/exhaustive-deps": "error",
      "no-restricted-imports": ["error", { patterns: [{ group: WINDOW_FENCE_IMPORTS, message: WINDOW_FENCE_RULE }] }],
    },
  },
  prettier,
);

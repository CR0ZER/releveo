import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import globals from "globals";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: ["dist", "target", "src-tauri", "crates", "src/lib/bindings.ts", "public"],
  },
  {
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    files: ["**/*.{ts,tsx}"],
    languageOptions: {
      ecmaVersion: 2022,
      globals: globals.browser,
    },
    plugins: {
      "react-hooks": reactHooks,
      "react-refresh": reactRefresh,
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      "react-refresh/only-export-components": ["warn", { allowConstantExport: true }],
      // Pas d'infobulle native de Windows : `data-tip` (voir components/ui/tip-layer.tsx).
      "no-restricted-syntax": [
        "error",
        {
          selector:
            "JSXOpeningElement[name.name=/^([a-z]|Button$|DropdownMenuTrigger$)/] > JSXAttribute[name.name='title']",
          message: "Infobulle native : utiliser data-tip (voir components/ui/tip-layer.tsx).",
        },
      ],
    },
  },
  {
    // Composants shadcn/ui : générés, ils exportent aussi leurs variantes.
    files: ["src/components/ui/**"],
    rules: { "react-refresh/only-export-components": "off" },
  },
);

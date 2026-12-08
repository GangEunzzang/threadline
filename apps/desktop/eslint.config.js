import boundaries from "eslint-plugin-boundaries";
import reactHooks from "eslint-plugin-react-hooks";
import tseslint from "typescript-eslint";

export default tseslint.config(
  { ignores: ["dist", "src-tauri"] },
  ...tseslint.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: { boundaries, "react-hooks": reactHooks },
    settings: {
      "import/resolver": { typescript: { project: "./tsconfig.json" }, node: true },
      "boundaries/elements": [
        { type: "app", pattern: "src/app/**" },
        { type: "feature", pattern: "src/features/*/**", capture: ["area"] },
        { type: "entity", pattern: "src/entities/*/**", capture: ["entity"] },
        { type: "shared", pattern: "src/shared/**" },
      ],
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      "boundaries/dependencies": [
        "error",
        {
          default: "disallow",
          policies: [
            { from: { element: { type: "app" } }, allow: [{ to: { element: { type: "app" } } }, { to: { element: { type: "feature" } } }, { to: { element: { type: "entity" } } }, { to: { element: { type: "shared" } } }] },
            { from: { element: { type: "feature" } }, allow: [{ to: { element: { type: "feature", captured: { area: "{{from.captured.area}}" } } } }, { to: { element: { type: "entity" } } }, { to: { element: { type: "shared" } } }] },
            { from: { element: { type: "entity" } }, allow: [{ to: { element: { type: "entity" } } }, { to: { element: { type: "shared" } } }] },
            { from: { element: { type: "shared" } }, allow: [{ to: { element: { type: "shared" } } }] },
          ],
        },
      ],
    },
  },
);

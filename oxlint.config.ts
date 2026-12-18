import type { OxlintConfig } from "oxlint";
import { defineConfig } from "oxlint";

const base = {
  ignorePatterns: ["**/public/*.js", "**/public/**/*.js"],
  env: { es2026: true, node: true },
  rules: {
    "@typescript-eslint/no-unused-vars": [
      "warn",
      { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }
    ],
    "no-unused-vars": [
      "warn",
      { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }
    ],
    "@typescript-eslint/no-misused-promises": [
      "off",
      { checksVoidReturn: { attributes: false } }
    ],
    "typescript/consistent-type-imports": [
      "warn",
      {
        prefer: "type-imports",
        fixStyle: "separate-type-imports"
      }
    ],
    "typescript/no-floating-promises": "off",
    "no-unused-expressions": "off",
    "import/no-namespace": "off",
    "prefer-const": "warn",
    "typescript/prefer-for-of": "off",
    "no-regex-spaces": "off",
    "no-ternary": "off",
    "jsx-a11y/html-has-lang": "off",
    "no-nested-ternary": "off",
    "no-unneeded-ternary": "off",
    "typescript/no-namespace": "off",
    "typescript/no-empty-interface": "off",
    "no-console": "off",
    "prefer-regex-literals": "off",
    "no-unsafe-finally": "off",
    "import/consistent-type-specifier-style": ["warn", "prefer-top-level"]
  },
  plugins: ["import", "typescript", "node", "jsx-a11y", "oxc"]
} satisfies OxlintConfig;

export default defineConfig({
  ...base,
  options: {
    typeAware: true,
    typeCheck: true,
    reportUnusedDisableDirectives: "warn",
    respectEslintDisableDirectives: true
  }
});

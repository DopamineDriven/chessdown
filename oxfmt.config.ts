import { builtinModules } from "node:module";
import type { OxfmtConfig } from "oxfmt";
import { defineConfig } from "oxfmt";

const nodeBuiltins = [
  ...builtinModules.flatMap((name) =>
    name.startsWith("node:") ? [name] : [name, `node:${name}`]
  ),
  "node:test"
];


const config = {
  arrowParens: "always",
  embeddedLanguageFormatting: "off",
  trailingComma: "none",
  printWidth: 80,
  sortImports: {
    newlinesBetween: false,
    sortSideEffects: false,
    internalPattern: ["@/"],
    customGroups: [
      {
        groupName: "node-builtins",
        modifiers: ["value"],
        elementNamePattern: nodeBuiltins
      },
      {
        groupName: "d0paminedriven-types",
        selector: "type",
        elementNamePattern: ["@d0paminedriven*", "@d0paminedriven*/**"]
      },
      {
        groupName: "late-types",
        selector: "type",
        elementNamePattern: ["[.@|]*", "[.@|]*/**"]
      },
      { groupName: "remaining-types", selector: "type" },
      { groupName: "aic", elementNamePattern: ["@d0paminedriven/**"] },
      { groupName: "at-alias", elementNamePattern: ["@/**"] },
      { groupName: "tilde-alias", elementNamePattern: ["~/**"] },
      { groupName: "dot-or-slash", elementNamePattern: [".*", ".*/**", "/**"] }
    ],
    groups: [
      "node-builtins",
      "remaining-types",
      "d0paminedriven-types",
      "aic",
      "unknown",
      "late-types",
      "at-alias",
      "tilde-alias",
      "dot-or-slash"
    ]
  }
} satisfies OxfmtConfig;

export default defineConfig(config);

import en from "../src/i18n/en.mjs";
import es from "../src/i18n/es.mjs";
import ru from "../src/i18n/ru.mjs";
import zh from "../src/i18n/zh.mjs";

// Product and protocol names are shared verbatim.
const catalogs = { en, es, zh, ru };
const invariant = new Set([
  "Workstation",
  "API",
  "SSH",
  "GET",
  "Compose",
  "/api/v1/snapshot",
  "ws portal process start",
  "ws portal catalog workspace add ./workspace.yaml",
  "⌘ K",
  "Ctrl K",
]);
const attributes = new Set([
  "title",
  "alt",
  "placeholder",
  "label",
  "aria-label",
  "aria-description",
  "aria-valuetext",
  "aria-roledescription",
  "aria-placeholder",
  "ariaLabel",
  "tooltip",
  "description",
  "helperText",
  "children",
  "aria-braillelabel",
  "aria-brailleroledescription",
  "defaultMessage",
  "emptyText",
  "hint",
]);

function nameOf(node) {
  return node.type === "MemberExpression" ? node.property.name : node.name;
}

// Walk only values that can reach the displayed text, not conditions, class
// names, lookup keys, callbacks or the arguments of arbitrary functions.
function strings(node, source, visit, seen = new Set()) {
  if (!node || seen.has(node)) return;
  seen.add(node);
  const walk = (child) => strings(child, source, visit, seen);
  switch (node.type) {
    case "JSXText":
    case "Literal":
      if (typeof node.value === "string") visit(node, node.value);
      break;
    case "JSXExpressionContainer":
      walk(node.expression);
      break;
    case "TemplateLiteral":
      for (const part of node.quasis) visit(part, part.value.cooked);
      node.expressions.forEach(walk);
      break;
    case "ConditionalExpression":
      walk(node.consequent);
      walk(node.alternate);
      break;
    case "LogicalExpression":
      if (node.operator !== "&&") walk(node.left);
      walk(node.right);
      break;
    case "BinaryExpression":
      if (node.operator === "+") {
        walk(node.left);
        walk(node.right);
      }
      break;
    case "ArrayExpression":
      node.elements.forEach(walk);
      break;
    case "Identifier":
      for (let scope = source.getScope(node); scope; scope = scope.upper) {
        const variable = scope.set.get(node.name);
        if (!variable) continue;
        const def = variable.defs[0];
        if (def?.parent?.kind === "const" && def.node.id.type === "Identifier")
          walk(def.node.init);
        break;
      }
      break;
  }
}

export default {
  meta: {
    type: "problem",
    schema: [],
    messages: {
      hardcoded: 'Wrap visible text "{{text}}" in t() and add translations.',
      missing: 'Missing {{language}} translation for "{{text}}".',
      dynamic:
        "Use one translation key with named placeholders instead of building a key.",
    },
  },
  create(context) {
    const source = context.sourceCode;
    function visible(node) {
      strings(node, source, (part, value) => {
        const text = value.trim();
        if (
          !/\p{L}/u.test(text) ||
          invariant.has(text.replace(/^[- ]+|[- ]+$/g, ""))
        )
          return;
        context.report({ node: part, messageId: "hardcoded", data: { text } });
      });
    }
    function key(node, allowEmpty = false) {
      if (!node) return;
      if (
        (node.type === "TemplateLiteral" && node.expressions.length) ||
        (node.type === "BinaryExpression" && node.operator === "+")
      ) {
        context.report({ node, messageId: "dynamic" });
        return;
      }
      strings(node, source, (part, text) => {
        if ((allowEmpty && text === "") || invariant.has(text)) return;
        for (const [language, catalog] of Object.entries(catalogs)) {
          if (
            !Object.hasOwn(catalog, text) ||
            typeof catalog[text] !== "string" ||
            !catalog[text].trim()
          )
            context.report({
              node: part,
              messageId: "missing",
              data: { text, language },
            });
        }
      });
    }
    return {
      JSXText: visible,
      JSXExpressionContainer(node) {
        if (node.parent.type !== "JSXAttribute") visible(node);
      },
      JSXAttribute(node) {
        const name = node.name.name;
        if (attributes.has(name)) visible(node.value);
        if (
          name === "value" &&
          node.parent.name.name === "input" &&
          node.parent.attributes.some(
            (a) =>
              a.name?.name === "type" &&
              ["button", "submit", "reset"].includes(a.value?.value),
          )
        )
          visible(node.value);
      },
      Property(node) {
        const name = node.key.name ?? node.key.value;
        if (["phase", "error"].includes(name)) key(node.value);
        if (
          attributes.has(name) ||
          /\.(ariaLabel|a11yDescription\.)/.test(name)
        )
          visible(node.value);
      },
      NewExpression(node) {
        if (
          node.callee.name === "Error" &&
          context.filename.endsWith("/api/socket.mjs")
        )
          key(node.arguments[0]);
      },
      AssignmentExpression(node) {
        if (
          node.left.object?.name === "document" &&
          nameOf(node.left) === "title"
        )
          visible(node.right);
      },
      CallExpression(node) {
        const name = nameOf(node.callee);
        const [first, second] = node.arguments;
        if (["alert", "confirm", "prompt"].includes(name)) visible(first);
        if (["t", "serverMessage"].includes(name)) key(first);
        if (["setError", "setNotice", "setCopy", "setPending"].includes(name))
          key(first, true);
        if (name === "translate") key(second);
      },
    };
  },
};

/**
 * The language, as the editor knows it: a grammar of MLK and the colours of what it finds.
 *
 * Painting is the client's business, the way it is in every editor. A language server
 * hands out semantic tokens — the names that are resolved, the types, the meanings —
 * and leaves the syntax to whoever is holding the text; of those two, this file is the
 * second, and the first is not built yet: the compiler does not resolve a name to
 * what it means as something an editor can ask for.
 *
 * So the colours come from a parse of the editor's own, next to the compiler's — and a
 * much smaller one, because all it has to do is say what a piece of text *is*: a tree
 * only decides colours here, never whether the code is right. That stays the compiler's:
 * what it complains about is marked by the diagnostics, not by the grammar.
 * The grammar is allowed to be behind the language it follows: what it does not know is
 * not an error, it is text with the colour of text.
 */
import {
    HighlightStyle,
    LanguageSupport,
    LRLanguage,
    syntaxHighlighting,
} from "@codemirror/language";
import { styleTags, tags } from "@lezer/highlight";

import { parser } from "./grammar/mlk";

/**
 * What each part of the syntax is called.
 *
 * A name is not listed: a page of code is mostly names, and painting them all makes the
 * rest harder to read. Only the names the grammar can tell apart from the others are
 * painted — a path written where a type belongs is a type name — and everything else keeps
 * the colour of text. A path written where a value belongs names whatever resolution says
 * it names, which a grammar does not know, so nothing of it is painted.
 */
const syntax = styleTags({
    // The keywords, which the grammar reads out of names: see `kw<...>` in the grammar.
    // The list is the one the lexer of the compiler knows the language by, and `_` with them,
    // which is what a pattern that binds nothing and a type that is inferred are written as:
    // a word the language does not have is not painted at all. A truth value is a keyword of
    // the lexer and a literal of the reader, so it is not listed here: see `tags.bool` below.
    "as class data deriving elif else end explicit fn fun if impl in let local match module private project pub required self then type use with _":
        tags.keyword,
    // An attribute is painted whole, `#[extern]` and all, which the `/...` says: what the `#`
    // introduces is a word of the language rather than a name the code gives to something,
    // and the words inside a node wear its colour only when the tag reaches them.
    "Attribute/...": tags.annotation,
    Comment: tags.comment,
    IntLiteral: tags.number,
    // A truth value is a literal like an integer, and it is painted like one: the words it is
    // written with are keywords of the language, and what a reader reads at them is the value.
    "false true": tags.bool,
    StringLiteral: tags.string,
    "Type/Path/PathSegment/Name": tags.typeName,
});

/** The grammar, dressed as the language of a CodeMirror view. */
export const mlkLanguage = LRLanguage.define({
    name: "mlk",
    parser: parser.configure({ props: [syntax] }),
    languageData: {
        commentTokens: { line: "//", block: { open: "/*", close: "*/" } },
    },
});

/**
 * What a painted part of the syntax looks like: the colours of the page, worn by code.
 *
 * The style is shared: the viewer of the text format ([`#lib/wat.js`]) wears the same one, because
 * a module a person reads beside the buffer is read in the colours of the buffer, and a keyword
 * is the accent wherever it is written.
 */
export const codeStyle = HighlightStyle.define([
    { tag: tags.keyword, color: "var(--accent)" },
    { tag: tags.comment, color: "var(--muted)", fontStyle: "italic" },
    { tag: tags.number, color: "var(--warning)" },
    { tag: tags.bool, color: "var(--warning)" },
    { tag: tags.string, color: "var(--ok)" },
    { tag: tags.annotation, color: "var(--ok)" },
    { tag: tags.typeName, color: "var(--type)" },
    // A name of the language is not painted — see the grammar above. A name of the text format
    // the back end writes is, `$app::main` and all: what the format names is what the module
    // calls the thing it declares, and the green says it is a name and not a word of the
    // language.
    { tag: tags.variableName, color: "var(--ok)" },
]);

/** The language of the editor, ready to be handed to a view. */
export function mlkLanguageSupport(): LanguageSupport {
    return new LanguageSupport(mlkLanguage, [syntaxHighlighting(codeStyle)]);
}

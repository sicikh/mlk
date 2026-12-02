import { EditorState } from "@codemirror/state";
import { getStyleTags, tags, type Tag } from "@lezer/highlight";
import { describe, expect, it } from "vitest";

import { mlkLanguage, mlkLanguageSupport } from "./highlight";
import { STARTER } from "./starter";

/** The tags the deepest node covering `at` is painted with. */
function tagsAt(source: string, at: number) {
    const tree = mlkLanguage.parser.parse(source);
    let found: readonly Tag[] = [];

    tree.iterate({
        enter(node) {
            if (node.from <= at && at < node.to) {
                const style = getStyleTags(node);

                if (style) found = style.tags;
            }
        },
    });

    return found;
}

/** Where a word of a source stands, as a word rather than a piece of another. */
function wordAt(source: string, word: string) {
    const at = source.search(new RegExp(`\\b${word}\\b`));

    if (at === -1) throw new Error(`the source holds no \`${word}\``);

    return at;
}

/** The nodes the grammar could not place: what a tree shows as `⚠`. */
function unexpectedNodes(source: string) {
    const tree = mlkLanguage.parser.parse(source);
    const found: string[] = [];

    tree.iterate({
        enter(node) {
            if (node.name === "⚠") found.push(node.name);
        },
    });

    return found;
}

describe("the colours of the language", () => {
    it("paints the keywords it reads out of names", () => {
        const source = `#[entry]\npub fun main() : Unit =\n    let x = 1 in\n    x\n`;

        for (const word of ["pub", "fun", "let", "in"])
            expect(tagsAt(source, wordAt(source, word))).toContain(
                tags.keyword,
            );
    });

    it("paints the words a class and an impl are written with", () => {
        const source = `class Eq[a] =
    required (eq)
    fun eq(x: a, y: a): Bool = true
end

impl int-eq : Eq[Int] =
    fun eq(x: Int, y: Int): Bool = x == y
end

fun one(): Int =
    local fun two(): Int = 2 in
    two()
`;

        for (const word of ["class", "required", "end", "impl", "local"])
            expect(tagsAt(source, wordAt(source, word))).toContain(
                tags.keyword,
            );
    });

    it("paints the words a data type derives and a match is written with", () => {
        const source = `data Color = Red | Green | Blue
    deriving color-eq : Eq

fun name(color: Color): String =
    match color with
    | Color::Red => "red"
    | _ => "other"
    end
`;

        for (const word of ["deriving", "match", "with", "end"])
            expect(tagsAt(source, wordAt(source, word))).toContain(
                tags.keyword,
            );
    });

    it("paints the words a choice is written with", () => {
        const source = `fun pick(flag: Bool) : Int =\n    if flag then 1 else 2\n`;

        for (const word of ["if", "then", "else"])
            expect(tagsAt(source, wordAt(source, word))).toContain(
                tags.keyword,
            );
    });

    it("paints use and as, for an import renamed where it is written", () => {
        const source = `use project::types::core as types\n\npub fun main() : Unit =\n    types->start()\n`;

        expect(tagsAt(source, source.indexOf("use"))).toContain(tags.keyword);
        expect(tagsAt(source, source.indexOf("as"))).toContain(tags.keyword);
    });

    it("paints the keyword a group takes the path itself with", () => {
        const source = `use std::{collections::{Map, Set}, prelude::{self, Int}}\n`;

        expect(tagsAt(source, wordAt(source, "self"))).toContain(tags.keyword);
        expect(tagsAt(source, wordAt(source, "use"))).toContain(tags.keyword);
    });

    it("paints a type where a type belongs, and the path it is written as", () => {
        const source = `fun main(x: core::Int) : Unit = 0\n`;

        expect(tagsAt(source, wordAt(source, "core"))).toContain(tags.typeName);
        expect(tagsAt(source, wordAt(source, "Int"))).toContain(tags.typeName);
        expect(tagsAt(source, wordAt(source, "Unit"))).toContain(tags.typeName);
    });

    it("paints a name the colour of text", () => {
        const source = `fun main() : Unit = 0\n`;

        // A page of code is mostly names, and painting them all makes the rest harder
        // to read: only what the grammar can tell apart is painted.
        expect(tagsAt(source, source.indexOf("main"))).toEqual([]);
        expect(tagsAt(source, source.indexOf("0"))).toContain(tags.number);
    });

    it("paints the literals of the language", () => {
        const source = `fun f() : Bool =\n    let x = 5 in\n    let y = "text" in\n    true\n`;

        expect(tagsAt(source, source.indexOf("5"))).toContain(tags.number);
        expect(tagsAt(source, source.indexOf('"text"'))).toContain(tags.string);
        expect(tagsAt(source, source.indexOf("true"))).toContain(tags.bool);
    });

    it("paints an attribute whole, the name inside it with it", () => {
        const source = `#[entry]\nfun main() : Unit = 0\n`;

        expect(tagsAt(source, source.indexOf("#[entry]"))).toContain(
            tags.annotation,
        );
        // The `/...` of the attribute says the tag reaches the words inside it: what the
        // `#` introduces is a word of the language, not a name the code gives to something.
        expect(tagsAt(source, wordAt(source, "entry"))).toContain(
            tags.annotation,
        );
    });

    it("paints a comment to the end of the line, and one that nests", () => {
        const line = `fun main() : Unit = 0 // note\n`;

        expect(tagsAt(line, line.indexOf("//"))).toContain(tags.comment);

        const block = `/* a\n/* b */\nc */\nfun main() : Unit = 0\n`;

        expect(tagsAt(block, block.indexOf("/*"))).toContain(tags.comment);
        expect(tagsAt(block, block.indexOf("fun"))).toContain(tags.keyword);
    });

    it("parses the program the editor opens with, without an error node", () => {
        const tree = mlkLanguage.parser.parse(STARTER);

        expect(tree.topNode.name).toBe("ModuleRoot");
        expect(unexpectedNodes(STARTER)).toEqual([]);
    });

    it("parses a field, a step, and a lambda written the way the language writes them", () => {
        const source = `fun added(config: Config, value: Int) : Int =
    let add = fn(x: Int) => x + value in
    config.server->load(add(1)).port
`;

        expect(unexpectedNodes(source)).toEqual([]);
    });

    it("parses a name with a prime and a name of another alphabet", () => {
        const source = `fun café(x: Int) : Int =
    let α' = x + 1 in
    α'

fun кафе-бар(x: Int) : Int = x
`;

        expect(unexpectedNodes(source)).toEqual([]);
    });

    it("says which tokens a comment of the language is written with", () => {
        const state = EditorState.create({
            doc: "",
            extensions: [mlkLanguageSupport()],
        });

        expect(state.languageDataAt("commentTokens", 0)).toEqual([
            { line: "//", block: { open: "/*", close: "*/" } },
        ]);
    });
});

//! Classes, impls, the constraints they bind, and the dictionaries a call supplies.
//!
//! The surface is the one of [ADR-0036] and [ADR-0037]: a class declares associated types,
//! methods, and the formula of the members an impl must provide; an impl declares a head, a
//! context, and its members or the entry it is another name for; a function binds constraints
//! between its type parameters and its values; and a call supplies dictionaries in braces.
//!
//! [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
//! [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md

use mlkc_parser_core::{
    parse_lists::{ParseNodeList, ParseSeparatedList},
    parse_recovery::{ParseRecoveryTokenSet, RecoveryResult},
    parsed_syntax::ParsedSyntax::{self, Present},
    prelude::*,
};
use mlkc_syntax::{
    SyntaxKind::{
        self, ASSOC_TYPE_DECL, ASSOC_TYPE_EQUATION, BOGUS, BOGUS_CLASS_MEMBER, BOGUS_IMPL_MEMBER,
        BOGUS_TYPE, CLASS_DECL, CLASS_MEMBER_LIST, CONSTRAINT_BINDER, CONSTRAINT_EQUATION,
        CONSTRAINT_LIST, CONSTRAINT_LIST_INNER, DERIVE_ENTRY, DERIVING_CLAUSE, DERIVING_LIST,
        DICTIONARY_ENTRY_LIST, DICTIONARY_ENTRY_NAMED, DICTIONARY_LIST, ENTRY, IDENT, IMPL_DECL,
        IMPL_ENTRY, IMPL_MEMBER_LIST, IMPL_MEMBERS, REQUIRED_CONJUNCTION, REQUIRED_DECL,
        REQUIRED_DISJUNCTION, REQUIRED_GROUP, REQUIRED_NAME, SUPERCLASS_LIST, TYPE_LIST,
    },
    T,
};

use crate::{
    parser::MlkParser,
    syntax::{
        attribute::{is_at_declaration, parse_attribute_list, parse_visibility},
        auxiliary::parse_name,
        module::{parse_fun_decl, parse_type_parameters},
        parse_error::{
            expected_class_member, expected_constraint, expected_derive_entry,
            expected_dictionary_entry, expected_impl_member, expected_name, expected_type,
        },
        ty::{parse_type, parse_type_args},
    },
};

/// The tokens a class member is recovered at: the start of the member that follows it, or the
/// `end` that closes the class.
const CLASS_MEMBER_RECOVERY_SET: TokenSet<SyntaxKind> =
    token_set![T![fun], T![type], T![required], T![end]];

/// The tokens an impl member is recovered at: the start of the member that follows it, or the
/// `end` that closes the impl.
const IMPL_MEMBER_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![fun], T![type], T![end]];

/// The tokens a broken constraint is recovered at: the constraint that follows it, or the end
/// of the block it belongs to.
const CONSTRAINT_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T!['}']];

/// The tokens a broken dictionary entry is recovered at: the entry that follows it, or the end
/// of the list it belongs to.
const DICTIONARY_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![T![,], T!['}']];

/// The tokens a broken derive entry is recovered at: the entry that follows it, or the start of
/// the next declaration, which is where the deriving clause ends.
const DERIVE_RECOVERY_SET: TokenSet<SyntaxKind> = token_set![
    T![,],
    T![#],
    T![pub],
    T![fun],
    T![data],
    T![type],
    T![class],
    T![impl],
    T![use],
    T![end],
    T![in]
];

/// Parses a class: `class Name[params] : Super = members end` ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
// test mlk a_class_declares_its_parameters_and_members
// pub class Eq[a] =
//     required (eq | neq)
//     fun eq(x: a, y: a): Bool = not(neq(x, y))
//     fun neq(x: a, y: a): Bool = not(eq(x, y))
// end
//
// test mlk a_class_may_entail_another
// class Ord[a] : Eq[a] =
//     fun compare(x: a, y: a): Ordering
// end
//
// test mlk a_class_member_may_be_an_associated_type
// class Index[c, k] =
//     type Output
//     fun get(collection: c, key: k): Output
// end
pub(crate) fn parse_class_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_declaration(p, T![class]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_attribute_list(p);
    parse_visibility(p);
    p.expect(T![class]);
    parse_name(p).or_add_diagnostic(p, expected_name);
    parse_type_parameters(p).ok();
    parse_superclasses(p).ok();
    p.expect(T![=]);
    ClassMemberListParse.parse_list(p);
    p.expect(T![end]);

    Present(m.complete(p, CLASS_DECL))
}

/// Parses the classes a class entails: `: Eq[a], Show[a]`.
fn parse_superclasses(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![:]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![:]);
    SuperclassListParse.parse_list(p);

    Present(m.complete(p, SUPERCLASS_LIST))
}

/// The classes a class entails, separated by commas and read until the `=` of the body.
struct SuperclassListParse;

impl ParseSeparatedList for SuperclassListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = TYPE_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        // A superclass that is not written is what the list's recovery is for.
        parse_type(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![=])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_TYPE, token_set![T![=]]),
            expected_type,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// The members of a class, in the order it writes them.
struct ClassMemberListParse;

impl ParseNodeList for ClassMemberListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = CLASS_MEMBER_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_class_member(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![end])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_CLASS_MEMBER, CLASS_MEMBER_RECOVERY_SET),
            expected_class_member,
        )
    }
}

/// Parses one member of a class: an associated type, a method, or the `required` formula.
fn parse_class_member(p: &mut MlkParser) -> ParsedSyntax {
    if is_at_declaration(p, T![fun]) {
        parse_fun_decl(p)
    } else if p.at(T![type]) {
        parse_assoc_type_decl(p)
    } else if p.at(T![required]) {
        parse_required_decl(p)
    } else {
        ParsedSyntax::Absent
    }
}

/// Parses an associated type, or the transparent alias under the class's namespace
/// ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
// test mlk an_associated_type_has_no_equation_in_the_class
// class Iterator[c] =
//     type Item
//     fun next(c: c): Item
// end
//
// test mlk a_class_alias_is_transparent
// class Collection[c] : Iterator[c] =
//     type Step[t] = (c) -> t
// end
fn parse_assoc_type_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![type]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![type]);
    parse_name(p).or_add_diagnostic(p, expected_name);
    parse_type_parameters(p).ok();
    parse_assoc_type_equation(p).ok();

    Present(m.complete(p, ASSOC_TYPE_DECL))
}

/// Parses the type an associated type stands for: the equation an impl provides, or the right
/// side of a class alias.
fn parse_assoc_type_equation(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![=]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![=]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, ASSOC_TYPE_EQUATION))
}

/// Parses the `required` formula of a class: the members an impl must provide even though the
/// class gives them a default ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
// test mlk a_required_formula_names_the_members_an_impl_must_provide
// class Eq[a] =
//     required (eq | neq)
//     fun eq(x: a, y: a): Bool = not(neq(x, y))
//     fun neq(x: a, y: a): Bool = not(eq(x, y))
// end
fn parse_required_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T![required]) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T![required]);
    parse_required_formula(p).or_add_diagnostic(p, expected_name);

    Present(m.complete(p, REQUIRED_DECL))
}

/// Parses a formula over the members of a class.
///
/// `,` is conjunction and binds tighter than `|`, which is disjunction; parentheses group
/// either. A formula is a binary tree of conjunctions and disjunctions, so that a reader of the
/// tree reads the formula without knowing the precedence.
fn parse_required_formula(p: &mut MlkParser) -> ParsedSyntax {
    let lhs = parse_required_conjunction(p);

    let ParsedSyntax::Present(mut lhs) = lhs else {
        return ParsedSyntax::Absent;
    };

    while p.at(T![|]) {
        let m = lhs.precede(p);

        p.bump(T![|]);
        parse_required_conjunction(p).or_add_diagnostic(p, expected_name);

        lhs = m.complete(p, REQUIRED_DISJUNCTION);
    }

    Present(lhs)
}

/// Parses the conjunction an alternation is made of: members and groups separated by commas.
fn parse_required_conjunction(p: &mut MlkParser) -> ParsedSyntax {
    let lhs = parse_required_operand(p);

    let ParsedSyntax::Present(mut lhs) = lhs else {
        return ParsedSyntax::Absent;
    };

    while p.at(T![,]) {
        let m = lhs.precede(p);

        p.bump(T![,]);
        parse_required_operand(p).or_add_diagnostic(p, expected_name);

        lhs = m.complete(p, REQUIRED_CONJUNCTION);
    }

    Present(lhs)
}

/// Parses one operand of a formula: a member's name, or a grouped formula.
fn parse_required_operand(p: &mut MlkParser) -> ParsedSyntax {
    if p.at(T!['(']) {
        let m = p.start();

        p.bump(T!['(']);
        parse_required_formula(p).or_add_diagnostic(p, expected_name);
        p.expect(T![')']);

        return Present(m.complete(p, REQUIRED_GROUP));
    }

    if !p.at(IDENT) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_name(p).or_add_diagnostic(p, expected_name);

    Present(m.complete(p, REQUIRED_NAME))
}

/// Whether the parser is at the deriving clause of a data declaration.
///
/// `deriving` is contextual: a declaration is headed by keywords of its own, and the word is
/// read as the clause only where the constructors of a data end.
pub(crate) fn is_at_deriving(p: &MlkParser) -> bool {
    p.at(IDENT) && p.cur_text() == "deriving"
}

/// Parses the deriving clause of a data declaration ([ADR-0039]).
///
/// [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
// test mlk a_data_type_may_derive_impls
// pub data Color = Red | Green | Blue
//     deriving color-eq : Eq,
//              color-ord : Ord
//
// test mlk a_derived_impl_may_be_written_pub
// pub data Color = Red | Green
//     deriving pub color-eq : Eq
pub(crate) fn parse_deriving_clause(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_deriving(p) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_name(p).or_add_diagnostic(p, expected_name);
    DerivingListParse.parse_list(p);

    Present(m.complete(p, DERIVING_CLAUSE))
}

/// The impls a data declaration derives, separated by commas.
struct DerivingListParse;

impl ParseSeparatedList for DerivingListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = DERIVING_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_derive_entry(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        // `pub` starts an entry of a deriving clause and an item of the module: which one it is
        // is what follows it ([ADR-0039]).
        //
        // [ADR-0039]: ../../docs/adr/0039-deriving-equality-ordering-and-show.md
        const ITEM_START: TokenSet<SyntaxKind> =
            token_set![T![#], T![fun], T![data], T![type], T![class], T![impl], T![
                use
            ]];

        p.at(T![#])
            || p.at(T![fun])
            || p.at(T![data])
            || p.at(T![type])
            || p.at(T![class])
            || p.at(T![impl])
            || p.at(T![use])
            || p.at(T![end])
            || p.at(T![in])
            || (p.at(T![pub]) && p.nth_at_ts(1, ITEM_START))
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS, DERIVE_RECOVERY_SET),
            expected_derive_entry,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_empty(&self) -> bool {
        false
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// Parses one derived impl: `['private'] name : Class[args] {context}`.
fn parse_derive_entry(p: &mut MlkParser) -> ParsedSyntax {
    if !(p.at(IDENT) || p.at(T![private]) || p.at(T![pub])) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    if !p.eat(T![private]) {
        p.eat(T![pub]);
    }
    parse_name(p).or_add_diagnostic(p, expected_name);
    p.expect(T![:]);
    parse_type(p).or_add_diagnostic(p, expected_type);
    parse_constraint_list(p).ok();

    Present(m.complete(p, DERIVE_ENTRY))
}

/// Parses an impl: `[pub] [explicit] impl name[params]{context} : Head = body`
/// ([ADR-0036]).
///
/// [ADR-0036]: ../../docs/adr/0036-classes-impls-associated-types.md
// test mlk an_impl_declares_a_dictionary_for_a_head
// pub impl eq-int : Eq[Int] =
//     fun eq(x: Int, y: Int): Bool = int-eq(x, y)
// end
//
// test mlk an_impl_binds_the_context_of_its_head
// impl ord-list[a]{ord-a : Ord[a]} : Ord[List[a]] =
//     fun compare(x: List[a], y: List[a]): Ordering = compare-list{ord-a}(x, y)
// end
//
// test mlk an_impl_may_be_explicit
// explicit impl to-string-all[a]{show-a : Show[a]} : ToString[a] =
//     fun to-string(x: a): String = show{show-a}(x)
// end
//
// test mlk an_impl_may_be_an_alias_of_an_entry
// impl to-string-person : ToString[Person] = to-string-all[Person]{show-person}
pub(crate) fn parse_impl_decl(p: &mut MlkParser) -> ParsedSyntax {
    if !is_at_impl(p) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_attribute_list(p);
    parse_visibility(p);
    p.eat(T![explicit]);
    p.expect(T![impl]);
    parse_name(p).or_add_diagnostic(p, expected_name);
    parse_type_parameters(p).ok();
    parse_constraint_list(p).ok();
    p.expect(T![:]);
    parse_type(p).or_add_diagnostic(p, expected_type);
    p.expect(T![=]);
    parse_impl_body(p).ok();

    Present(m.complete(p, IMPL_DECL))
}

/// Whether the parser is at an impl declaration: the attributes and the modifiers are read
/// before the keyword, and `explicit` stands between the visibility and the `impl`.
pub(crate) fn is_at_impl(p: &mut MlkParser) -> bool {
    let mut index = 0;

    while p.nth_at(index, T![#])
        && p.nth_at(index + 1, T!['['])
        && p.nth_at(index + 2, IDENT)
        && p.nth_at(index + 3, T![']'])
    {
        index += 4;
    }

    if p.nth_at(index, T![pub]) {
        index += 1;
    }

    if p.nth_at(index, T![explicit]) {
        index += 1;
    }

    p.nth_at(index, T![impl])
}

/// Parses the body of an impl: the members it declares, or the entry it is another name for.
fn parse_impl_body(p: &mut MlkParser) -> ParsedSyntax {
    if p.at(T![end]) || is_at_declaration(p, T![fun]) || p.at(T![type]) {
        let m = p.start();

        ImplMemberListParse.parse_list(p);
        p.expect(T![end]);

        return Present(m.complete(p, IMPL_MEMBERS));
    }

    if p.at(IDENT) {
        let m = p.start();

        parse_entry_fields(p);

        return Present(m.complete(p, IMPL_ENTRY));
    }

    // The impl writes neither a member nor an entry, and the `=` is what a reader is told
    // about: the body is an empty list, so what follows the declaration is read as itself.
    let m = p.start();

    ImplMemberListParse.parse_list(p);
    p.expect(T![end]);

    Present(m.complete(p, IMPL_MEMBERS))
}

/// The members of an impl.
struct ImplMemberListParse;

impl ParseNodeList for ImplMemberListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = IMPL_MEMBER_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_impl_member(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T![end])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS_IMPL_MEMBER, IMPL_MEMBER_RECOVERY_SET),
            expected_impl_member,
        )
    }
}

/// Parses one member of an impl: a method with its body, or an associated-type equation.
fn parse_impl_member(p: &mut MlkParser) -> ParsedSyntax {
    if is_at_declaration(p, T![fun]) {
        parse_fun_decl(p)
    } else if p.at(T![type]) {
        parse_assoc_type_decl(p)
    } else {
        ParsedSyntax::Absent
    }
}

/// Parses the constraints a function or an impl binds: `{ord-a : Ord[a], Item[i] = a}`
/// ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
// test mlk a_function_binds_the_constraints_of_its_parameters
// fun sort[a]{ord-a : Ord[a]}(xs : a) : a =
//     xs
//
// test mlk a_constraint_may_ascribe_an_associated_type
// fun first[a, i]{iter : Iterator[i], Iterator::Item[i] = a}(it : i) : a =
//     next{iter}(it)
pub(crate) fn parse_constraint_list(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['{']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['{']);
    ConstraintListParse.parse_list(p);
    p.expect(T!['}']);

    Present(m.complete(p, CONSTRAINT_LIST))
}

/// The constraints between the braces.
struct ConstraintListParse;

impl ParseSeparatedList for ConstraintListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = CONSTRAINT_LIST_INNER;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_constraint(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T!['}'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS, CONSTRAINT_RECOVERY_SET),
            expected_constraint,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// Parses one constraint: a binder for a class application, or an equation ascribing an
/// associated type.
fn parse_constraint(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(IDENT) {
        return ParsedSyntax::Absent;
    }

    // A binder is written `name : Class[args]`; an equation starts with the projection and is
    // told apart by the `::` of its path, which is a token of its own.
    if p.nth_at(1, T![:]) {
        let m = p.start();

        parse_name(p).or_add_diagnostic(p, expected_name);
        p.bump(T![:]);
        parse_type(p).or_add_diagnostic(p, expected_type);

        return Present(m.complete(p, CONSTRAINT_BINDER));
    }

    let m = p.start();

    parse_type(p).or_add_diagnostic(p, expected_type);
    p.expect(T![=]);
    parse_type(p).or_add_diagnostic(p, expected_type);

    Present(m.complete(p, CONSTRAINT_EQUATION))
}

/// Parses the dictionaries a call supplies: `{show-int, eq-a = eq-int}` ([ADR-0037]).
///
/// [ADR-0037]: ../../docs/adr/0037-goal-resolution-and-dictionaries.md
// test mlk a_call_supplies_the_dictionaries_it_chooses
// fun described(): String =
//     show{show-int}(1)
pub(crate) fn parse_dictionary_list(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(T!['{']) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    p.bump(T!['{']);
    DictionaryListParse.parse_list(p);
    p.expect(T!['}']);

    Present(m.complete(p, DICTIONARY_LIST))
}

/// The entries between the braces of a dictionary list.
struct DictionaryListParse;

impl ParseSeparatedList for DictionaryListParse {
    type Kind = SyntaxKind;
    type Parser<'source> = MlkParser<'source>;

    const LIST_KIND: SyntaxKind = DICTIONARY_ENTRY_LIST;

    fn parse_element(&mut self, p: &mut MlkParser) -> ParsedSyntax {
        parse_dictionary_entry(p)
    }

    fn is_at_list_end(&self, p: &mut MlkParser) -> bool {
        p.at(T!['}'])
    }

    fn recover(&mut self, p: &mut MlkParser, parsed_element: ParsedSyntax) -> RecoveryResult {
        parsed_element.or_recover_with_token_set(
            p,
            &ParseRecoveryTokenSet::new(BOGUS, DICTIONARY_RECOVERY_SET),
            expected_dictionary_entry,
        )
    }

    fn separating_element_kind(&mut self) -> SyntaxKind {
        T![,]
    }

    fn allow_trailing_separating_element(&self) -> bool {
        true
    }
}

/// Parses one dictionary: an entry, or an entry filling a named binder.
fn parse_dictionary_entry(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(IDENT) {
        return ParsedSyntax::Absent;
    }

    if !p.nth_at(1, T![=]) {
        return parse_entry(p);
    }

    let m = p.start();

    parse_name(p).or_add_diagnostic(p, expected_name);
    p.bump(T![=]);
    parse_entry(p).or_add_diagnostic(p, expected_dictionary_entry);

    Present(m.complete(p, DICTIONARY_ENTRY_NAMED))
}

/// Parses a dictionary expression: the name of an impl or of a binder, the type arguments it is
/// applied to, and the dictionaries its own context takes.
fn parse_entry(p: &mut MlkParser) -> ParsedSyntax {
    if !p.at(IDENT) {
        return ParsedSyntax::Absent;
    }

    let m = p.start();

    parse_entry_fields(p);

    Present(m.complete(p, ENTRY))
}

/// The fields an entry and the entry an impl is another name for share.
fn parse_entry_fields(p: &mut MlkParser) {
    parse_name(p).or_add_diagnostic(p, expected_name);
    parse_type_args(p).ok();
    parse_dictionary_list(p).ok();
}

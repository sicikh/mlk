//! Generated file, do not edit by hand, see `xtask/codegen`

#![allow(dead_code)]
#![allow(unused)]
#![expect(
    clippy::undocumented_unsafe_blocks,
    reason = "every expansion of `map_syntax_node!` casts a node under a match on its kind"
)]
#![expect(
    clippy::missing_errors_doc,
    reason = "every generated accessor returns the field or the error that says the node has none"
)]
use std::fmt::{Debug, Formatter};

use mlkc_rowan::{
    AstNode, AstNodeList, AstNodeListIterator, AstNodeSlotMap, AstSeparatedList,
    AstSeparatedListNodesIterator, RawSyntaxKind, SyntaxKindSet, SyntaxResult, support,
};
use serde::{
    Serialize, Serializer,
    ser::{SerializeMap, SerializeSeq},
};

#[cfg_attr(
    not(test),
    expect(
        clippy::enum_glob_use,
        reason = "the accessors of a generated node name the kinds of the grammar it was made for"
    )
)]
use crate::{
    MlkLanguage as Language, SyntaxElement, SyntaxElementChildren,
    SyntaxKind::{self as SyntaxKind, *},
    SyntaxList, SyntaxNode, SyntaxToken,
    macros::map_syntax_node,
};
#[doc = r" Sentinel value indicating a missing element in a dynamic node, where"]
#[doc = r" the slots are not statically known."]
pub(crate) const SLOT_MAP_EMPTY_VALUE: u8 = u8::MAX;
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AdtConstructors {
    pub(crate) syntax: SyntaxNode,
}
impl AdtConstructors {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> AdtConstructorsFields {
        AdtConstructorsFields {
            eq_token: self.eq_token(),
            bitwise_or_token: self.bitwise_or_token(),
            constructors: self.constructors(),
        }
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn bitwise_or_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 1usize)
    }
    pub fn constructors(&self) -> ConstructorList {
        support::list(&self.syntax, 2usize)
    }
}
impl Serialize for AdtConstructors {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AdtConstructors")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct AdtConstructorsFields {
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub bitwise_or_token: Option<SyntaxToken>,
    pub constructors: ConstructorList,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AdtDecl {
    pub(crate) syntax: SyntaxNode,
}
impl AdtDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> AdtDeclFields {
        AdtDeclFields {
            attributes: self.attributes(),
            visibility_token: self.visibility_token(),
            data_token: self.data_token(),
            name: self.name(),
            parameters: self.parameters(),
            fields: self.fields(),
            constructors: self.constructors(),
            deriving: self.deriving(),
        }
    }
    pub fn attributes(&self) -> AttributeList {
        support::list(&self.syntax, 0usize)
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 1usize)
    }
    pub fn data_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn parameters(&self) -> Option<TypeParameters> {
        support::node(&self.syntax, 4usize)
    }
    pub fn fields(&self) -> Option<AdtFields> {
        support::node(&self.syntax, 5usize)
    }
    pub fn constructors(&self) -> Option<AdtConstructors> {
        support::node(&self.syntax, 6usize)
    }
    pub fn deriving(&self) -> Option<DerivingClause> {
        support::node(&self.syntax, 7usize)
    }
}
impl Serialize for AdtDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AdtDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct AdtDeclFields {
    pub attributes: AttributeList,
    pub visibility_token: Option<SyntaxToken>,
    pub data_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub parameters: Option<TypeParameters>,
    pub fields: Option<AdtFields>,
    pub constructors: Option<AdtConstructors>,
    pub deriving: Option<DerivingClause>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AdtFields {
    pub(crate) syntax: SyntaxNode,
}
impl AdtFields {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> AdtFieldsFields {
        AdtFieldsFields {
            l_paren_token: self.l_paren_token(),
            fields: self.fields(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn fields(&self) -> AdtFieldList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for AdtFields {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AdtFields")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct AdtFieldsFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub fields: AdtFieldList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ArrowParameter {
    pub(crate) syntax: SyntaxNode,
}
impl ArrowParameter {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ArrowParameterFields {
        ArrowParameterFields { ty: self.ty() }
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for ArrowParameter {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ArrowParameter")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ArrowParameterFields {
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ArrowType {
    pub(crate) syntax: SyntaxNode,
}
impl ArrowType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ArrowTypeFields {
        ArrowTypeFields {
            parameters: self.parameters(),
            arrow_token: self.arrow_token(),
            result: self.result(),
        }
    }
    pub fn parameters(&self) -> SyntaxResult<ArrowParameterList> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn arrow_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn result(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for ArrowType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ArrowType")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ArrowTypeFields {
    pub parameters: SyntaxResult<ArrowParameterList>,
    pub arrow_token: SyntaxResult<SyntaxToken>,
    pub result: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AssocTypeDecl {
    pub(crate) syntax: SyntaxNode,
}
impl AssocTypeDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> AssocTypeDeclFields {
        AssocTypeDeclFields {
            type_token: self.type_token(),
            name: self.name(),
            parameters: self.parameters(),
            equation: self.equation(),
        }
    }
    pub fn type_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn parameters(&self) -> Option<TypeParameters> {
        support::node(&self.syntax, 2usize)
    }
    pub fn equation(&self) -> Option<AssocTypeEquation> {
        support::node(&self.syntax, 3usize)
    }
}
impl Serialize for AssocTypeDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AssocTypeDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct AssocTypeDeclFields {
    pub type_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub parameters: Option<TypeParameters>,
    pub equation: Option<AssocTypeEquation>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AssocTypeEquation {
    pub(crate) syntax: SyntaxNode,
}
impl AssocTypeEquation {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> AssocTypeEquationFields {
        AssocTypeEquationFields {
            eq_token: self.eq_token(),
            ty: self.ty(),
        }
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for AssocTypeEquation {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AssocTypeEquation")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct AssocTypeEquationFields {
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Attribute {
    pub(crate) syntax: SyntaxNode,
}
impl Attribute {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> AttributeFields {
        AttributeFields {
            hash_token: self.hash_token(),
            l_brack_token: self.l_brack_token(),
            name: self.name(),
            r_brack_token: self.r_brack_token(),
        }
    }
    pub fn hash_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn l_brack_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 2usize)
    }
    pub fn r_brack_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 3usize)
    }
}
impl Serialize for Attribute {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Attribute")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct AttributeFields {
    pub hash_token: SyntaxResult<SyntaxToken>,
    pub l_brack_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub r_brack_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BinExpr {
    pub(crate) syntax: SyntaxNode,
}
impl BinExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> BinExprFields {
        BinExprFields {
            lhs: self.lhs(),
            operator_token: self.operator_token(),
            rhs: self.rhs(),
        }
    }
    pub fn lhs(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn operator_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn rhs(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for BinExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BinExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct BinExprFields {
    pub lhs: SyntaxResult<Expr>,
    pub operator_token: SyntaxResult<SyntaxToken>,
    pub rhs: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BoolLiteral {
    pub(crate) syntax: SyntaxNode,
}
impl BoolLiteral {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> BoolLiteralFields {
        BoolLiteralFields {
            value: self.value(),
        }
    }
    pub fn value(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for BoolLiteral {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BoolLiteral")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct BoolLiteralFields {
    pub value: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct CallExpr {
    pub(crate) syntax: SyntaxNode,
}
impl CallExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> CallExprFields {
        CallExprFields {
            function: self.function(),
            dictionaries: self.dictionaries(),
            l_paren_token: self.l_paren_token(),
            arguments: self.arguments(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn function(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn dictionaries(&self) -> Option<DictionaryList> {
        support::node(&self.syntax, 1usize)
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn arguments(&self) -> ArgumentList {
        support::list(&self.syntax, 3usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 4usize)
    }
}
impl Serialize for CallExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "CallExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct CallExprFields {
    pub function: SyntaxResult<Expr>,
    pub dictionaries: Option<DictionaryList>,
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub arguments: ArgumentList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ClassDecl {
    pub(crate) syntax: SyntaxNode,
}
impl ClassDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ClassDeclFields {
        ClassDeclFields {
            attributes: self.attributes(),
            visibility_token: self.visibility_token(),
            class_token: self.class_token(),
            name: self.name(),
            parameters: self.parameters(),
            superclasses: self.superclasses(),
            eq_token: self.eq_token(),
            members: self.members(),
            end_token: self.end_token(),
        }
    }
    pub fn attributes(&self) -> AttributeList {
        support::list(&self.syntax, 0usize)
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 1usize)
    }
    pub fn class_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn parameters(&self) -> Option<TypeParameters> {
        support::node(&self.syntax, 4usize)
    }
    pub fn superclasses(&self) -> Option<SuperclassList> {
        support::node(&self.syntax, 5usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 6usize)
    }
    pub fn members(&self) -> ClassMemberList {
        support::list(&self.syntax, 7usize)
    }
    pub fn end_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 8usize)
    }
}
impl Serialize for ClassDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ClassDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ClassDeclFields {
    pub attributes: AttributeList,
    pub visibility_token: Option<SyntaxToken>,
    pub class_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub parameters: Option<TypeParameters>,
    pub superclasses: Option<SuperclassList>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub members: ClassMemberList,
    pub end_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ConstraintBinder {
    pub(crate) syntax: SyntaxNode,
}
impl ConstraintBinder {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ConstraintBinderFields {
        ConstraintBinderFields {
            name: self.name(),
            colon_token: self.colon_token(),
            ty: self.ty(),
        }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for ConstraintBinder {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ConstraintBinder")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ConstraintBinderFields {
    pub name: SyntaxResult<Name>,
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ConstraintEquation {
    pub(crate) syntax: SyntaxNode,
}
impl ConstraintEquation {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ConstraintEquationFields {
        ConstraintEquationFields {
            lhs: self.lhs(),
            eq_token: self.eq_token(),
            rhs: self.rhs(),
        }
    }
    pub fn lhs(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn rhs(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for ConstraintEquation {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ConstraintEquation")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ConstraintEquationFields {
    pub lhs: SyntaxResult<Type>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub rhs: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ConstraintList {
    pub(crate) syntax: SyntaxNode,
}
impl ConstraintList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ConstraintListFields {
        ConstraintListFields {
            l_curly_token: self.l_curly_token(),
            constraints: self.constraints(),
            r_curly_token: self.r_curly_token(),
        }
    }
    pub fn l_curly_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn constraints(&self) -> ConstraintListInner {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_curly_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for ConstraintList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ConstraintList")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ConstraintListFields {
    pub l_curly_token: SyntaxResult<SyntaxToken>,
    pub constraints: ConstraintListInner,
    pub r_curly_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Constructor {
    pub(crate) syntax: SyntaxNode,
}
impl Constructor {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ConstructorFields {
        ConstructorFields {
            visibility_token: self.visibility_token(),
            name: self.name(),
            fields: self.fields(),
        }
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 0usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn fields(&self) -> Option<AdtFields> {
        support::node(&self.syntax, 2usize)
    }
}
impl Serialize for Constructor {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Constructor")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ConstructorFields {
    pub visibility_token: Option<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub fields: Option<AdtFields>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ConstructorPat {
    pub(crate) syntax: SyntaxNode,
}
impl ConstructorPat {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ConstructorPatFields {
        ConstructorPatFields {
            path: self.path(),
            l_paren_token: self.l_paren_token(),
            arguments: self.arguments(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn path(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn arguments(&self) -> PatternArgumentList {
        support::list(&self.syntax, 2usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 3usize)
    }
}
impl Serialize for ConstructorPat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ConstructorPat")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ConstructorPatFields {
    pub path: SyntaxResult<Path>,
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub arguments: PatternArgumentList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DeriveEntry {
    pub(crate) syntax: SyntaxNode,
}
impl DeriveEntry {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> DeriveEntryFields {
        DeriveEntryFields {
            visibility_token: self.visibility_token(),
            name: self.name(),
            colon_token: self.colon_token(),
            class: self.class(),
            constraints: self.constraints(),
        }
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 0usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn class(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn constraints(&self) -> Option<ConstraintList> {
        support::node(&self.syntax, 4usize)
    }
}
impl Serialize for DeriveEntry {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "DeriveEntry")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct DeriveEntryFields {
    pub visibility_token: Option<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub class: SyntaxResult<Type>,
    pub constraints: Option<ConstraintList>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DerivingClause {
    pub(crate) syntax: SyntaxNode,
}
impl DerivingClause {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> DerivingClauseFields {
        DerivingClauseFields {
            keyword: self.keyword(),
            entries: self.entries(),
        }
    }
    pub fn keyword(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn entries(&self) -> DerivingList {
        support::list(&self.syntax, 1usize)
    }
}
impl Serialize for DerivingClause {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "DerivingClause")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct DerivingClauseFields {
    pub keyword: SyntaxResult<Name>,
    pub entries: DerivingList,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DictionaryEntryNamed {
    pub(crate) syntax: SyntaxNode,
}
impl DictionaryEntryNamed {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> DictionaryEntryNamedFields {
        DictionaryEntryNamedFields {
            binder: self.binder(),
            eq_token: self.eq_token(),
            entry: self.entry(),
        }
    }
    pub fn binder(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn entry(&self) -> SyntaxResult<Entry> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for DictionaryEntryNamed {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "DictionaryEntryNamed")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct DictionaryEntryNamedFields {
    pub binder: SyntaxResult<Name>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub entry: SyntaxResult<Entry>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DictionaryList {
    pub(crate) syntax: SyntaxNode,
}
impl DictionaryList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> DictionaryListFields {
        DictionaryListFields {
            l_curly_token: self.l_curly_token(),
            entries: self.entries(),
            r_curly_token: self.r_curly_token(),
        }
    }
    pub fn l_curly_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn entries(&self) -> DictionaryEntryList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_curly_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for DictionaryList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "DictionaryList")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct DictionaryListFields {
    pub l_curly_token: SyntaxResult<SyntaxToken>,
    pub entries: DictionaryEntryList,
    pub r_curly_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ElseBranch {
    pub(crate) syntax: SyntaxNode,
}
impl ElseBranch {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ElseBranchFields {
        ElseBranchFields {
            else_token: self.else_token(),
            expr: self.expr(),
        }
    }
    pub fn else_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn expr(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for ElseBranch {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ElseBranch")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ElseBranchFields {
    pub else_token: SyntaxResult<SyntaxToken>,
    pub expr: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    pub(crate) syntax: SyntaxNode,
}
impl Entry {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> EntryFields {
        EntryFields {
            name: self.name(),
            type_args: self.type_args(),
            dictionaries: self.dictionaries(),
        }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn type_args(&self) -> Option<TypeArgs> {
        support::node(&self.syntax, 1usize)
    }
    pub fn dictionaries(&self) -> Option<DictionaryList> {
        support::node(&self.syntax, 2usize)
    }
}
impl Serialize for Entry {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Entry")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct EntryFields {
    pub name: SyntaxResult<Name>,
    pub type_args: Option<TypeArgs>,
    pub dictionaries: Option<DictionaryList>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FieldExpr {
    pub(crate) syntax: SyntaxNode,
}
impl FieldExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> FieldExprFields {
        FieldExprFields {
            receiver: self.receiver(),
            dot_token: self.dot_token(),
            field: self.field(),
        }
    }
    pub fn receiver(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn dot_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn field(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for FieldExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "FieldExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct FieldExprFields {
    pub receiver: SyntaxResult<Expr>,
    pub dot_token: SyntaxResult<SyntaxToken>,
    pub field: SyntaxResult<Name>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FunBody {
    pub(crate) syntax: SyntaxNode,
}
impl FunBody {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> FunBodyFields {
        FunBodyFields {
            eq_token: self.eq_token(),
            expr: self.expr(),
        }
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn expr(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for FunBody {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "FunBody")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct FunBodyFields {
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub expr: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FunDecl {
    pub(crate) syntax: SyntaxNode,
}
impl FunDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> FunDeclFields {
        FunDeclFields {
            attributes: self.attributes(),
            visibility_token: self.visibility_token(),
            fun_token: self.fun_token(),
            name: self.name(),
            type_parameters: self.type_parameters(),
            constraints: self.constraints(),
            parameters: self.parameters(),
            return_type_annotation: self.return_type_annotation(),
            body: self.body(),
        }
    }
    pub fn attributes(&self) -> AttributeList {
        support::list(&self.syntax, 0usize)
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 1usize)
    }
    pub fn fun_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn type_parameters(&self) -> Option<TypeParameters> {
        support::node(&self.syntax, 4usize)
    }
    pub fn constraints(&self) -> Option<ConstraintList> {
        support::node(&self.syntax, 5usize)
    }
    pub fn parameters(&self) -> SyntaxResult<Parameters> {
        support::required_node(&self.syntax, 6usize)
    }
    pub fn return_type_annotation(&self) -> Option<FunReturnTypeAnnotation> {
        support::node(&self.syntax, 7usize)
    }
    pub fn body(&self) -> Option<FunBody> {
        support::node(&self.syntax, 8usize)
    }
}
impl Serialize for FunDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "FunDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct FunDeclFields {
    pub attributes: AttributeList,
    pub visibility_token: Option<SyntaxToken>,
    pub fun_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub type_parameters: Option<TypeParameters>,
    pub constraints: Option<ConstraintList>,
    pub parameters: SyntaxResult<Parameters>,
    pub return_type_annotation: Option<FunReturnTypeAnnotation>,
    pub body: Option<FunBody>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FunReturnTypeAnnotation {
    pub(crate) syntax: SyntaxNode,
}
impl FunReturnTypeAnnotation {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> FunReturnTypeAnnotationFields {
        FunReturnTypeAnnotationFields {
            colon_token: self.colon_token(),
            return_type: self.return_type(),
        }
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn return_type(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for FunReturnTypeAnnotation {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "FunReturnTypeAnnotation")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct FunReturnTypeAnnotationFields {
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub return_type: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct IfArm {
    pub(crate) syntax: SyntaxNode,
}
impl IfArm {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> IfArmFields {
        IfArmFields {
            elif_token: self.elif_token(),
            condition: self.condition(),
            then_token: self.then_token(),
            body: self.body(),
        }
    }
    pub fn elif_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn condition(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn then_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn body(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 3usize)
    }
}
impl Serialize for IfArm {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "IfArm")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct IfArmFields {
    pub elif_token: SyntaxResult<SyntaxToken>,
    pub condition: SyntaxResult<Expr>,
    pub then_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct IfExpr {
    pub(crate) syntax: SyntaxNode,
}
impl IfExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> IfExprFields {
        IfExprFields {
            if_token: self.if_token(),
            condition: self.condition(),
            then_token: self.then_token(),
            then_branch: self.then_branch(),
            arms: self.arms(),
            else_branch: self.else_branch(),
        }
    }
    pub fn if_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn condition(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn then_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn then_branch(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn arms(&self) -> IfArmList {
        support::list(&self.syntax, 4usize)
    }
    pub fn else_branch(&self) -> Option<ElseBranch> {
        support::node(&self.syntax, 5usize)
    }
}
impl Serialize for IfExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "IfExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct IfExprFields {
    pub if_token: SyntaxResult<SyntaxToken>,
    pub condition: SyntaxResult<Expr>,
    pub then_token: SyntaxResult<SyntaxToken>,
    pub then_branch: SyntaxResult<Expr>,
    pub arms: IfArmList,
    pub else_branch: Option<ElseBranch>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ImplDecl {
    pub(crate) syntax: SyntaxNode,
}
impl ImplDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ImplDeclFields {
        ImplDeclFields {
            attributes: self.attributes(),
            visibility_token: self.visibility_token(),
            explicit_token: self.explicit_token(),
            impl_token: self.impl_token(),
            name: self.name(),
            parameters: self.parameters(),
            constraints: self.constraints(),
            colon_token: self.colon_token(),
            head: self.head(),
            eq_token: self.eq_token(),
            body: self.body(),
        }
    }
    pub fn attributes(&self) -> AttributeList {
        support::list(&self.syntax, 0usize)
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 1usize)
    }
    pub fn explicit_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 2usize)
    }
    pub fn impl_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 3usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 4usize)
    }
    pub fn parameters(&self) -> Option<TypeParameters> {
        support::node(&self.syntax, 5usize)
    }
    pub fn constraints(&self) -> Option<ConstraintList> {
        support::node(&self.syntax, 6usize)
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 7usize)
    }
    pub fn head(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 8usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 9usize)
    }
    pub fn body(&self) -> SyntaxResult<ImplBody> {
        support::required_node(&self.syntax, 10usize)
    }
}
impl Serialize for ImplDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ImplDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ImplDeclFields {
    pub attributes: AttributeList,
    pub visibility_token: Option<SyntaxToken>,
    pub explicit_token: Option<SyntaxToken>,
    pub impl_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub parameters: Option<TypeParameters>,
    pub constraints: Option<ConstraintList>,
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub head: SyntaxResult<Type>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<ImplBody>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ImplEntry {
    pub(crate) syntax: SyntaxNode,
}
impl ImplEntry {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ImplEntryFields {
        ImplEntryFields {
            name: self.name(),
            type_args: self.type_args(),
            dictionaries: self.dictionaries(),
        }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn type_args(&self) -> Option<TypeArgs> {
        support::node(&self.syntax, 1usize)
    }
    pub fn dictionaries(&self) -> Option<DictionaryList> {
        support::node(&self.syntax, 2usize)
    }
}
impl Serialize for ImplEntry {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ImplEntry")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ImplEntryFields {
    pub name: SyntaxResult<Name>,
    pub type_args: Option<TypeArgs>,
    pub dictionaries: Option<DictionaryList>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ImplMembers {
    pub(crate) syntax: SyntaxNode,
}
impl ImplMembers {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ImplMembersFields {
        ImplMembersFields {
            members: self.members(),
            end_token: self.end_token(),
        }
    }
    pub fn members(&self) -> ImplMemberList {
        support::list(&self.syntax, 0usize)
    }
    pub fn end_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
}
impl Serialize for ImplMembers {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ImplMembers")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ImplMembersFields {
    pub members: ImplMemberList,
    pub end_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ImplType {
    pub(crate) syntax: SyntaxNode,
}
impl ImplType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ImplTypeFields {
        ImplTypeFields {
            impl_token: self.impl_token(),
            bound: self.bound(),
        }
    }
    pub fn impl_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn bound(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for ImplType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ImplType")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ImplTypeFields {
    pub impl_token: SyntaxResult<SyntaxToken>,
    pub bound: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct InferType {
    pub(crate) syntax: SyntaxNode,
}
impl InferType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> InferTypeFields {
        InferTypeFields {
            underscore_token: self.underscore_token(),
        }
    }
    pub fn underscore_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for InferType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "InferType")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct InferTypeFields {
    pub underscore_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct IntLiteral {
    pub(crate) syntax: SyntaxNode,
}
impl IntLiteral {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> IntLiteralFields {
        IntLiteralFields {
            value_token: self.value_token(),
        }
    }
    pub fn value_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for IntLiteral {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "IntLiteral")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct IntLiteralFields {
    pub value_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LambdaExpr {
    pub(crate) syntax: SyntaxNode,
}
impl LambdaExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> LambdaExprFields {
        LambdaExprFields {
            fn_token: self.fn_token(),
            l_paren_token: self.l_paren_token(),
            parameters: self.parameters(),
            r_paren_token: self.r_paren_token(),
            fat_arrow_token: self.fat_arrow_token(),
            body: self.body(),
        }
    }
    pub fn fn_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn parameters(&self) -> LambdaParameterList {
        support::list(&self.syntax, 2usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 3usize)
    }
    pub fn fat_arrow_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 4usize)
    }
    pub fn body(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 5usize)
    }
}
impl Serialize for LambdaExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "LambdaExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct LambdaExprFields {
    pub fn_token: SyntaxResult<SyntaxToken>,
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub parameters: LambdaParameterList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
    pub fat_arrow_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LetExpr {
    pub(crate) syntax: SyntaxNode,
}
impl LetExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> LetExprFields {
        LetExprFields {
            let_token: self.let_token(),
            pat: self.pat(),
            eq_token: self.eq_token(),
            expr: self.expr(),
            in_token: self.in_token(),
            body: self.body(),
        }
    }
    pub fn let_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn pat(&self) -> SyntaxResult<Pat> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn expr(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn in_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 4usize)
    }
    pub fn body(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 5usize)
    }
}
impl Serialize for LetExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "LetExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct LetExprFields {
    pub let_token: SyntaxResult<SyntaxToken>,
    pub pat: SyntaxResult<Pat>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub expr: SyntaxResult<Expr>,
    pub in_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LiteralPat {
    pub(crate) syntax: SyntaxNode,
}
impl LiteralPat {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> LiteralPatFields {
        LiteralPatFields {
            literal: self.literal(),
        }
    }
    pub fn literal(&self) -> SyntaxResult<Literal> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for LiteralPat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "LiteralPat")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct LiteralPatFields {
    pub literal: SyntaxResult<Literal>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LocalExpr {
    pub(crate) syntax: SyntaxNode,
}
impl LocalExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> LocalExprFields {
        LocalExprFields {
            local_token: self.local_token(),
            items: self.items(),
            in_token: self.in_token(),
            body: self.body(),
        }
    }
    pub fn local_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn items(&self) -> ModuleItemList {
        support::list(&self.syntax, 1usize)
    }
    pub fn in_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn body(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 3usize)
    }
}
impl Serialize for LocalExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "LocalExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct LocalExprFields {
    pub local_token: SyntaxResult<SyntaxToken>,
    pub items: ModuleItemList,
    pub in_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MatchArm {
    pub(crate) syntax: SyntaxNode,
}
impl MatchArm {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> MatchArmFields {
        MatchArmFields {
            bitwise_or_token: self.bitwise_or_token(),
            pat: self.pat(),
            fat_arrow_token: self.fat_arrow_token(),
            body: self.body(),
        }
    }
    pub fn bitwise_or_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 0usize)
    }
    pub fn pat(&self) -> SyntaxResult<Pat> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn fat_arrow_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn body(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 3usize)
    }
}
impl Serialize for MatchArm {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "MatchArm")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct MatchArmFields {
    pub bitwise_or_token: Option<SyntaxToken>,
    pub pat: SyntaxResult<Pat>,
    pub fat_arrow_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MatchExpr {
    pub(crate) syntax: SyntaxNode,
}
impl MatchExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> MatchExprFields {
        MatchExprFields {
            match_token: self.match_token(),
            scrutinee: self.scrutinee(),
            with_token: self.with_token(),
            arms: self.arms(),
            end_token: self.end_token(),
        }
    }
    pub fn match_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn scrutinee(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn with_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn arms(&self) -> MatchArmList {
        support::list(&self.syntax, 3usize)
    }
    pub fn end_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 4usize)
    }
}
impl Serialize for MatchExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "MatchExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct MatchExprFields {
    pub match_token: SyntaxResult<SyntaxToken>,
    pub scrutinee: SyntaxResult<Expr>,
    pub with_token: SyntaxResult<SyntaxToken>,
    pub arms: MatchArmList,
    pub end_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ModulePreamble {
    pub(crate) syntax: SyntaxNode,
}
impl ModulePreamble {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ModulePreambleFields {
        ModulePreambleFields {
            attributes: self.attributes(),
            module_token: self.module_token(),
            name: self.name(),
        }
    }
    pub fn attributes(&self) -> AttributeList {
        support::list(&self.syntax, 0usize)
    }
    pub fn module_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn name(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for ModulePreamble {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ModulePreamble")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ModulePreambleFields {
    pub attributes: AttributeList,
    pub module_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Path>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ModuleRoot {
    pub(crate) syntax: SyntaxNode,
}
impl ModuleRoot {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ModuleRootFields {
        ModuleRootFields {
            bom_token: self.bom_token(),
            preamble: self.preamble(),
            items: self.items(),
            eof_token: self.eof_token(),
        }
    }
    pub fn bom_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 0usize)
    }
    pub fn preamble(&self) -> Option<ModulePreamble> {
        support::node(&self.syntax, 1usize)
    }
    pub fn items(&self) -> ModuleItemList {
        support::list(&self.syntax, 2usize)
    }
    pub fn eof_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 3usize)
    }
}
impl Serialize for ModuleRoot {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ModuleRoot")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ModuleRootFields {
    pub bom_token: Option<SyntaxToken>,
    pub preamble: Option<ModulePreamble>,
    pub items: ModuleItemList,
    pub eof_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Name {
    pub(crate) syntax: SyntaxNode,
}
impl Name {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> NameFields {
        NameFields {
            value_token: self.value_token(),
        }
    }
    pub fn value_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for Name {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Name")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct NameFields {
    pub value_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct NamedField {
    pub(crate) syntax: SyntaxNode,
}
impl NamedField {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> NamedFieldFields {
        NamedFieldFields {
            name: self.name(),
            colon_token: self.colon_token(),
            ty: self.ty(),
        }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for NamedField {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "NamedField")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct NamedFieldFields {
    pub name: SyntaxResult<Name>,
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct NamedPatternArgument {
    pub(crate) syntax: SyntaxNode,
}
impl NamedPatternArgument {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> NamedPatternArgumentFields {
        NamedPatternArgumentFields {
            name: self.name(),
            eq_token: self.eq_token(),
            pat: self.pat(),
        }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn pat(&self) -> SyntaxResult<Pat> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for NamedPatternArgument {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "NamedPatternArgument")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct NamedPatternArgumentFields {
    pub name: SyntaxResult<Name>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub pat: SyntaxResult<Pat>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Parameter {
    pub(crate) syntax: SyntaxNode,
}
impl Parameter {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ParameterFields {
        ParameterFields {
            pat: self.pat(),
            type_annotation: self.type_annotation(),
        }
    }
    pub fn pat(&self) -> SyntaxResult<Pat> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn type_annotation(&self) -> Option<TypeAnnotation> {
        support::node(&self.syntax, 1usize)
    }
}
impl Serialize for Parameter {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Parameter")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ParameterFields {
    pub pat: SyntaxResult<Pat>,
    pub type_annotation: Option<TypeAnnotation>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Parameters {
    pub(crate) syntax: SyntaxNode,
}
impl Parameters {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ParametersFields {
        ParametersFields {
            l_paren_token: self.l_paren_token(),
            items: self.items(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn items(&self) -> ParameterList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for Parameters {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Parameters")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ParametersFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub items: ParameterList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ParenExpr {
    pub(crate) syntax: SyntaxNode,
}
impl ParenExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ParenExprFields {
        ParenExprFields {
            l_paren_token: self.l_paren_token(),
            expr: self.expr(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn expr(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for ParenExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ParenExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ParenExprFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub expr: SyntaxResult<Expr>,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ParenPat {
    pub(crate) syntax: SyntaxNode,
}
impl ParenPat {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ParenPatFields {
        ParenPatFields {
            l_paren_token: self.l_paren_token(),
            pat: self.pat(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn pat(&self) -> SyntaxResult<Pat> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for ParenPat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ParenPat")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ParenPatFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub pat: SyntaxResult<Pat>,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ParenType {
    pub(crate) syntax: SyntaxNode,
}
impl ParenType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ParenTypeFields {
        ParenTypeFields {
            l_paren_token: self.l_paren_token(),
            items: self.items(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn items(&self) -> TypeList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for ParenType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ParenType")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ParenTypeFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub items: TypeList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Path {
    pub(crate) syntax: SyntaxNode,
}
impl Path {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PathFields {
        PathFields {
            qualifier: self.qualifier(),
            segment: self.segment(),
        }
    }
    pub fn qualifier(&self) -> Option<PathQualifier> {
        support::node(&self.syntax, 0usize)
    }
    pub fn segment(&self) -> SyntaxResult<PathSegment> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for Path {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Path")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PathFields {
    pub qualifier: Option<PathQualifier>,
    pub segment: SyntaxResult<PathSegment>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathExpr {
    pub(crate) syntax: SyntaxNode,
}
impl PathExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PathExprFields {
        PathExprFields { path: self.path() }
    }
    pub fn path(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for PathExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PathExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PathExprFields {
    pub path: SyntaxResult<Path>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathPat {
    pub(crate) syntax: SyntaxNode,
}
impl PathPat {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PathPatFields {
        PathPatFields { path: self.path() }
    }
    pub fn path(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for PathPat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PathPat")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PathPatFields {
    pub path: SyntaxResult<Path>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathQualifier {
    pub(crate) syntax: SyntaxNode,
}
impl PathQualifier {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PathQualifierFields {
        PathQualifierFields {
            path: self.path(),
            double_colon_token: self.double_colon_token(),
        }
    }
    pub fn path(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn double_colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
}
impl Serialize for PathQualifier {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PathQualifier")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PathQualifierFields {
    pub path: SyntaxResult<Path>,
    pub double_colon_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathSegment {
    pub(crate) syntax: SyntaxNode,
}
impl PathSegment {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PathSegmentFields {
        PathSegmentFields {
            root: self.root(),
            type_args: self.type_args(),
        }
    }
    pub fn root(&self) -> SyntaxResult<PathRoot> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn type_args(&self) -> Option<TypeArgs> {
        support::node(&self.syntax, 1usize)
    }
}
impl Serialize for PathSegment {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PathSegment")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PathSegmentFields {
    pub root: SyntaxResult<PathRoot>,
    pub type_args: Option<TypeArgs>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathType {
    pub(crate) syntax: SyntaxNode,
}
impl PathType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PathTypeFields {
        PathTypeFields { path: self.path() }
    }
    pub fn path(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for PathType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PathType")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PathTypeFields {
    pub path: SyntaxResult<Path>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PipeExpr {
    pub(crate) syntax: SyntaxNode,
}
impl PipeExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PipeExprFields {
        PipeExprFields {
            lhs: self.lhs(),
            pipe_token: self.pipe_token(),
            step: self.step(),
        }
    }
    pub fn lhs(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn pipe_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn step(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for PipeExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PipeExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PipeExprFields {
    pub lhs: SyntaxResult<Expr>,
    pub pipe_token: SyntaxResult<SyntaxToken>,
    pub step: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PlaceholderExpr {
    pub(crate) syntax: SyntaxNode,
}
impl PlaceholderExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PlaceholderExprFields {
        PlaceholderExprFields {
            underscore_token: self.underscore_token(),
        }
    }
    pub fn underscore_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for PlaceholderExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PlaceholderExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PlaceholderExprFields {
    pub underscore_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PositionalField {
    pub(crate) syntax: SyntaxNode,
}
impl PositionalField {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> PositionalFieldFields {
        PositionalFieldFields { ty: self.ty() }
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for PositionalField {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PositionalField")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct PositionalFieldFields {
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Project {
    pub(crate) syntax: SyntaxNode,
}
impl Project {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> ProjectFields {
        ProjectFields {
            project_token: self.project_token(),
        }
    }
    pub fn project_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for Project {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Project")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct ProjectFields {
    pub project_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RequiredConjunction {
    pub(crate) syntax: SyntaxNode,
}
impl RequiredConjunction {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> RequiredConjunctionFields {
        RequiredConjunctionFields {
            lhs: self.lhs(),
            comma_token: self.comma_token(),
            rhs: self.rhs(),
        }
    }
    pub fn lhs(&self) -> SyntaxResult<RequiredFormula> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn comma_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn rhs(&self) -> SyntaxResult<RequiredFormula> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for RequiredConjunction {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "RequiredConjunction")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct RequiredConjunctionFields {
    pub lhs: SyntaxResult<RequiredFormula>,
    pub comma_token: SyntaxResult<SyntaxToken>,
    pub rhs: SyntaxResult<RequiredFormula>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RequiredDecl {
    pub(crate) syntax: SyntaxNode,
}
impl RequiredDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> RequiredDeclFields {
        RequiredDeclFields {
            required_token: self.required_token(),
            formula: self.formula(),
        }
    }
    pub fn required_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn formula(&self) -> SyntaxResult<RequiredFormula> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for RequiredDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "RequiredDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct RequiredDeclFields {
    pub required_token: SyntaxResult<SyntaxToken>,
    pub formula: SyntaxResult<RequiredFormula>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RequiredDisjunction {
    pub(crate) syntax: SyntaxNode,
}
impl RequiredDisjunction {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> RequiredDisjunctionFields {
        RequiredDisjunctionFields {
            lhs: self.lhs(),
            bitwise_or_token: self.bitwise_or_token(),
            rhs: self.rhs(),
        }
    }
    pub fn lhs(&self) -> SyntaxResult<RequiredFormula> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn bitwise_or_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn rhs(&self) -> SyntaxResult<RequiredFormula> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for RequiredDisjunction {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "RequiredDisjunction")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct RequiredDisjunctionFields {
    pub lhs: SyntaxResult<RequiredFormula>,
    pub bitwise_or_token: SyntaxResult<SyntaxToken>,
    pub rhs: SyntaxResult<RequiredFormula>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RequiredGroup {
    pub(crate) syntax: SyntaxNode,
}
impl RequiredGroup {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> RequiredGroupFields {
        RequiredGroupFields {
            l_paren_token: self.l_paren_token(),
            formula: self.formula(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn formula(&self) -> SyntaxResult<RequiredFormula> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for RequiredGroup {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "RequiredGroup")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct RequiredGroupFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub formula: SyntaxResult<RequiredFormula>,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RequiredName {
    pub(crate) syntax: SyntaxNode,
}
impl RequiredName {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> RequiredNameFields {
        RequiredNameFields { name: self.name() }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
}
impl Serialize for RequiredName {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "RequiredName")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct RequiredNameFields {
    pub name: SyntaxResult<Name>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct StringLiteral {
    pub(crate) syntax: SyntaxNode,
}
impl StringLiteral {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> StringLiteralFields {
        StringLiteralFields {
            value_token: self.value_token(),
        }
    }
    pub fn value_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for StringLiteral {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "StringLiteral")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct StringLiteralFields {
    pub value_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SuperclassList {
    pub(crate) syntax: SyntaxNode,
}
impl SuperclassList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> SuperclassListFields {
        SuperclassListFields {
            colon_token: self.colon_token(),
            types: self.types(),
        }
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn types(&self) -> TypeList {
        support::list(&self.syntax, 1usize)
    }
}
impl Serialize for SuperclassList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "SuperclassList")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct SuperclassListFields {
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub types: TypeList,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TupleType {
    pub(crate) syntax: SyntaxNode,
}
impl TupleType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TupleTypeFields {
        TupleTypeFields {
            l_paren_token: self.l_paren_token(),
            items: self.items(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn items(&self) -> TypeList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for TupleType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TupleType")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TupleTypeFields {
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub items: TypeList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeAliasDecl {
    pub(crate) syntax: SyntaxNode,
}
impl TypeAliasDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeAliasDeclFields {
        TypeAliasDeclFields {
            attributes: self.attributes(),
            visibility_token: self.visibility_token(),
            type_token: self.type_token(),
            name: self.name(),
            parameters: self.parameters(),
            eq_token: self.eq_token(),
            ty: self.ty(),
        }
    }
    pub fn attributes(&self) -> AttributeList {
        support::list(&self.syntax, 0usize)
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 1usize)
    }
    pub fn type_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 3usize)
    }
    pub fn parameters(&self) -> Option<TypeParameters> {
        support::node(&self.syntax, 4usize)
    }
    pub fn eq_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 5usize)
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 6usize)
    }
}
impl Serialize for TypeAliasDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeAliasDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeAliasDeclFields {
    pub attributes: AttributeList,
    pub visibility_token: Option<SyntaxToken>,
    pub type_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
    pub parameters: Option<TypeParameters>,
    pub eq_token: SyntaxResult<SyntaxToken>,
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeAnnotation {
    pub(crate) syntax: SyntaxNode,
}
impl TypeAnnotation {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeAnnotationFields {
        TypeAnnotationFields {
            colon_token: self.colon_token(),
            ty: self.ty(),
        }
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn ty(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for TypeAnnotation {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeAnnotation")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeAnnotationFields {
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub ty: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeArgs {
    pub(crate) syntax: SyntaxNode,
}
impl TypeArgs {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeArgsFields {
        TypeArgsFields {
            l_brack_token: self.l_brack_token(),
            type_arg_list: self.type_arg_list(),
            r_brack_token: self.r_brack_token(),
        }
    }
    pub fn l_brack_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn type_arg_list(&self) -> TypeArgList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_brack_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for TypeArgs {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeArgs")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeArgsFields {
    pub l_brack_token: SyntaxResult<SyntaxToken>,
    pub type_arg_list: TypeArgList,
    pub r_brack_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeLambda {
    pub(crate) syntax: SyntaxNode,
}
impl TypeLambda {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeLambdaFields {
        TypeLambdaFields {
            fn_token: self.fn_token(),
            parameters: self.parameters(),
            fat_arrow_token: self.fat_arrow_token(),
            body: self.body(),
        }
    }
    pub fn fn_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn parameters(&self) -> SyntaxResult<TypeParameters> {
        support::required_node(&self.syntax, 1usize)
    }
    pub fn fat_arrow_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
    pub fn body(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 3usize)
    }
}
impl Serialize for TypeLambda {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeLambda")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeLambdaFields {
    pub fn_token: SyntaxResult<SyntaxToken>,
    pub parameters: SyntaxResult<TypeParameters>,
    pub fat_arrow_token: SyntaxResult<SyntaxToken>,
    pub body: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeParameter {
    pub(crate) syntax: SyntaxNode,
}
impl TypeParameter {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeParameterFields {
        TypeParameterFields {
            name: self.name(),
            kind: self.kind(),
        }
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn kind(&self) -> Option<TypeParameterKind> {
        support::node(&self.syntax, 1usize)
    }
}
impl Serialize for TypeParameter {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeParameter")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeParameterFields {
    pub name: SyntaxResult<Name>,
    pub kind: Option<TypeParameterKind>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeParameterKind {
    pub(crate) syntax: SyntaxNode,
}
impl TypeParameterKind {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeParameterKindFields {
        TypeParameterKindFields {
            colon_token: self.colon_token(),
            kind: self.kind(),
        }
    }
    pub fn colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn kind(&self) -> SyntaxResult<Type> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for TypeParameterKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeParameterKind")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeParameterKindFields {
    pub colon_token: SyntaxResult<SyntaxToken>,
    pub kind: SyntaxResult<Type>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TypeParameters {
    pub(crate) syntax: SyntaxNode,
}
impl TypeParameters {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> TypeParametersFields {
        TypeParametersFields {
            l_brack_token: self.l_brack_token(),
            parameters: self.parameters(),
            r_brack_token: self.r_brack_token(),
        }
    }
    pub fn l_brack_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn parameters(&self) -> TypeParameterList {
        support::list(&self.syntax, 1usize)
    }
    pub fn r_brack_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 2usize)
    }
}
impl Serialize for TypeParameters {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeParameters")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct TypeParametersFields {
    pub l_brack_token: SyntaxResult<SyntaxToken>,
    pub parameters: TypeParameterList,
    pub r_brack_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UfcsCall {
    pub(crate) syntax: SyntaxNode,
}
impl UfcsCall {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UfcsCallFields {
        UfcsCallFields {
            receiver: self.receiver(),
            arrow_token: self.arrow_token(),
            callee: self.callee(),
            dictionaries: self.dictionaries(),
            l_paren_token: self.l_paren_token(),
            arguments: self.arguments(),
            r_paren_token: self.r_paren_token(),
        }
    }
    pub fn receiver(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn arrow_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn callee(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 2usize)
    }
    pub fn dictionaries(&self) -> Option<DictionaryList> {
        support::node(&self.syntax, 3usize)
    }
    pub fn l_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 4usize)
    }
    pub fn arguments(&self) -> ArgumentList {
        support::list(&self.syntax, 5usize)
    }
    pub fn r_paren_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 6usize)
    }
}
impl Serialize for UfcsCall {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UfcsCall")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UfcsCallFields {
    pub receiver: SyntaxResult<Expr>,
    pub arrow_token: SyntaxResult<SyntaxToken>,
    pub callee: SyntaxResult<Path>,
    pub dictionaries: Option<DictionaryList>,
    pub l_paren_token: SyntaxResult<SyntaxToken>,
    pub arguments: ArgumentList,
    pub r_paren_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UnaryExpr {
    pub(crate) syntax: SyntaxNode,
}
impl UnaryExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UnaryExprFields {
        UnaryExprFields {
            operator_token: self.operator_token(),
            operand: self.operand(),
        }
    }
    pub fn operator_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn operand(&self) -> SyntaxResult<Expr> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for UnaryExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UnaryExpr")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UnaryExprFields {
    pub operator_token: SyntaxResult<SyntaxToken>,
    pub operand: SyntaxResult<Expr>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UseAlias {
    pub(crate) syntax: SyntaxNode,
}
impl UseAlias {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UseAliasFields {
        UseAliasFields {
            as_token: self.as_token(),
            name: self.name(),
        }
    }
    pub fn as_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn name(&self) -> SyntaxResult<Name> {
        support::required_node(&self.syntax, 1usize)
    }
}
impl Serialize for UseAlias {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UseAlias")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UseAliasFields {
    pub as_token: SyntaxResult<SyntaxToken>,
    pub name: SyntaxResult<Name>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UseDecl {
    pub(crate) syntax: SyntaxNode,
}
impl UseDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UseDeclFields {
        UseDeclFields {
            visibility_token: self.visibility_token(),
            use_token: self.use_token(),
            tree: self.tree(),
        }
    }
    pub fn visibility_token(&self) -> Option<SyntaxToken> {
        support::token(&self.syntax, 0usize)
    }
    pub fn use_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn tree(&self) -> SyntaxResult<UseTree> {
        support::required_node(&self.syntax, 2usize)
    }
}
impl Serialize for UseDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UseDecl")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UseDeclFields {
    pub visibility_token: Option<SyntaxToken>,
    pub use_token: SyntaxResult<SyntaxToken>,
    pub tree: SyntaxResult<UseTree>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UseGroup {
    pub(crate) syntax: SyntaxNode,
}
impl UseGroup {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UseGroupFields {
        UseGroupFields {
            double_colon_token: self.double_colon_token(),
            l_curly_token: self.l_curly_token(),
            items: self.items(),
            r_curly_token: self.r_curly_token(),
        }
    }
    pub fn double_colon_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn l_curly_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 1usize)
    }
    pub fn items(&self) -> UseGroupItemList {
        support::list(&self.syntax, 2usize)
    }
    pub fn r_curly_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 3usize)
    }
}
impl Serialize for UseGroup {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UseGroup")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UseGroupFields {
    pub double_colon_token: SyntaxResult<SyntaxToken>,
    pub l_curly_token: SyntaxResult<SyntaxToken>,
    pub items: UseGroupItemList,
    pub r_curly_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UseSelf {
    pub(crate) syntax: SyntaxNode,
}
impl UseSelf {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UseSelfFields {
        UseSelfFields {
            self_token: self.self_token(),
            alias: self.alias(),
        }
    }
    pub fn self_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
    pub fn alias(&self) -> Option<UseAlias> {
        support::node(&self.syntax, 1usize)
    }
}
impl Serialize for UseSelf {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UseSelf")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UseSelfFields {
    pub self_token: SyntaxResult<SyntaxToken>,
    pub alias: Option<UseAlias>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct UseTree {
    pub(crate) syntax: SyntaxNode,
}
impl UseTree {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> UseTreeFields {
        UseTreeFields {
            path: self.path(),
            group: self.group(),
            alias: self.alias(),
        }
    }
    pub fn path(&self) -> SyntaxResult<Path> {
        support::required_node(&self.syntax, 0usize)
    }
    pub fn group(&self) -> Option<UseGroup> {
        support::node(&self.syntax, 1usize)
    }
    pub fn alias(&self) -> Option<UseAlias> {
        support::node(&self.syntax, 2usize)
    }
}
impl Serialize for UseTree {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UseTree")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct UseTreeFields {
    pub path: SyntaxResult<Path>,
    pub group: Option<UseGroup>,
    pub alias: Option<UseAlias>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct WildcardPat {
    pub(crate) syntax: SyntaxNode,
}
impl WildcardPat {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn as_fields(&self) -> WildcardPatFields {
        WildcardPatFields {
            underscore_token: self.underscore_token(),
        }
    }
    pub fn underscore_token(&self) -> SyntaxResult<SyntaxToken> {
        support::required_token(&self.syntax, 0usize)
    }
}
impl Serialize for WildcardPat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "WildcardPat")?;
        state.serialize_entry("fields", &self.as_fields())?;
        state.end()
    }
}
#[derive(Serialize)]
pub struct WildcardPatFields {
    pub underscore_token: SyntaxResult<SyntaxToken>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum AdtField {
    NamedField(NamedField),
    PositionalField(PositionalField),
}
impl Serialize for AdtField {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::NamedField(it) => it.serialize(serializer),
            Self::PositionalField(it) => it.serialize(serializer),
        }
    }
}
impl AdtField {
    pub fn as_named_field(&self) -> Option<&NamedField> {
        match &self {
            Self::NamedField(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_positional_field(&self) -> Option<&PositionalField> {
        match &self {
            Self::PositionalField(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum AnyParameter {
    BogusParameter(BogusParameter),
    Parameter(Parameter),
}
impl Serialize for AnyParameter {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::BogusParameter(it) => it.serialize(serializer),
            Self::Parameter(it) => it.serialize(serializer),
        }
    }
}
impl AnyParameter {
    pub fn as_bogus_parameter(&self) -> Option<&BogusParameter> {
        match &self {
            Self::BogusParameter(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_parameter(&self) -> Option<&Parameter> {
        match &self {
            Self::Parameter(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ArrowParameterList {
    ArrowParameter(ArrowParameter),
    TupleType(TupleType),
}
impl Serialize for ArrowParameterList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::ArrowParameter(it) => it.serialize(serializer),
            Self::TupleType(it) => it.serialize(serializer),
        }
    }
}
impl ArrowParameterList {
    pub fn as_arrow_parameter(&self) -> Option<&ArrowParameter> {
        match &self {
            Self::ArrowParameter(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_tuple_type(&self) -> Option<&TupleType> {
        match &self {
            Self::TupleType(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ClassMember {
    AssocTypeDecl(AssocTypeDecl),
    BogusClassMember(BogusClassMember),
    FunDecl(FunDecl),
    RequiredDecl(RequiredDecl),
}
impl Serialize for ClassMember {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::AssocTypeDecl(it) => it.serialize(serializer),
            Self::BogusClassMember(it) => it.serialize(serializer),
            Self::FunDecl(it) => it.serialize(serializer),
            Self::RequiredDecl(it) => it.serialize(serializer),
        }
    }
}
impl ClassMember {
    pub fn as_assoc_type_decl(&self) -> Option<&AssocTypeDecl> {
        match &self {
            Self::AssocTypeDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_bogus_class_member(&self) -> Option<&BogusClassMember> {
        match &self {
            Self::BogusClassMember(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_fun_decl(&self) -> Option<&FunDecl> {
        match &self {
            Self::FunDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_required_decl(&self) -> Option<&RequiredDecl> {
        match &self {
            Self::RequiredDecl(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Constraint {
    ConstraintBinder(ConstraintBinder),
    ConstraintEquation(ConstraintEquation),
}
impl Serialize for Constraint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::ConstraintBinder(it) => it.serialize(serializer),
            Self::ConstraintEquation(it) => it.serialize(serializer),
        }
    }
}
impl Constraint {
    pub fn as_constraint_binder(&self) -> Option<&ConstraintBinder> {
        match &self {
            Self::ConstraintBinder(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_constraint_equation(&self) -> Option<&ConstraintEquation> {
        match &self {
            Self::ConstraintEquation(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum DictionaryEntry {
    DictionaryEntryNamed(DictionaryEntryNamed),
    Entry(Entry),
}
impl Serialize for DictionaryEntry {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::DictionaryEntryNamed(it) => it.serialize(serializer),
            Self::Entry(it) => it.serialize(serializer),
        }
    }
}
impl DictionaryEntry {
    pub fn as_dictionary_entry_named(&self) -> Option<&DictionaryEntryNamed> {
        match &self {
            Self::DictionaryEntryNamed(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_entry(&self) -> Option<&Entry> {
        match &self {
            Self::Entry(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Expr {
    BinExpr(BinExpr),
    BogusExpr(BogusExpr),
    CallExpr(CallExpr),
    FieldExpr(FieldExpr),
    IfExpr(IfExpr),
    LambdaExpr(LambdaExpr),
    LetExpr(LetExpr),
    Literal(Literal),
    LocalExpr(LocalExpr),
    MatchExpr(MatchExpr),
    ParenExpr(ParenExpr),
    PathExpr(PathExpr),
    PipeExpr(PipeExpr),
    PlaceholderExpr(PlaceholderExpr),
    UfcsCall(UfcsCall),
    UnaryExpr(UnaryExpr),
}
impl Serialize for Expr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::BinExpr(it) => it.serialize(serializer),
            Self::BogusExpr(it) => it.serialize(serializer),
            Self::CallExpr(it) => it.serialize(serializer),
            Self::FieldExpr(it) => it.serialize(serializer),
            Self::IfExpr(it) => it.serialize(serializer),
            Self::LambdaExpr(it) => it.serialize(serializer),
            Self::LetExpr(it) => it.serialize(serializer),
            Self::Literal(it) => it.serialize(serializer),
            Self::LocalExpr(it) => it.serialize(serializer),
            Self::MatchExpr(it) => it.serialize(serializer),
            Self::ParenExpr(it) => it.serialize(serializer),
            Self::PathExpr(it) => it.serialize(serializer),
            Self::PipeExpr(it) => it.serialize(serializer),
            Self::PlaceholderExpr(it) => it.serialize(serializer),
            Self::UfcsCall(it) => it.serialize(serializer),
            Self::UnaryExpr(it) => it.serialize(serializer),
        }
    }
}
impl Expr {
    pub fn as_bin_expr(&self) -> Option<&BinExpr> {
        match &self {
            Self::BinExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_bogus_expr(&self) -> Option<&BogusExpr> {
        match &self {
            Self::BogusExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_call_expr(&self) -> Option<&CallExpr> {
        match &self {
            Self::CallExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_field_expr(&self) -> Option<&FieldExpr> {
        match &self {
            Self::FieldExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_if_expr(&self) -> Option<&IfExpr> {
        match &self {
            Self::IfExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_lambda_expr(&self) -> Option<&LambdaExpr> {
        match &self {
            Self::LambdaExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_let_expr(&self) -> Option<&LetExpr> {
        match &self {
            Self::LetExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_literal(&self) -> Option<&Literal> {
        match &self {
            Self::Literal(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_local_expr(&self) -> Option<&LocalExpr> {
        match &self {
            Self::LocalExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_match_expr(&self) -> Option<&MatchExpr> {
        match &self {
            Self::MatchExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_paren_expr(&self) -> Option<&ParenExpr> {
        match &self {
            Self::ParenExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_path_expr(&self) -> Option<&PathExpr> {
        match &self {
            Self::PathExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_pipe_expr(&self) -> Option<&PipeExpr> {
        match &self {
            Self::PipeExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_placeholder_expr(&self) -> Option<&PlaceholderExpr> {
        match &self {
            Self::PlaceholderExpr(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_ufcs_call(&self) -> Option<&UfcsCall> {
        match &self {
            Self::UfcsCall(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_unary_expr(&self) -> Option<&UnaryExpr> {
        match &self {
            Self::UnaryExpr(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ImplBody {
    ImplEntry(ImplEntry),
    ImplMembers(ImplMembers),
}
impl Serialize for ImplBody {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::ImplEntry(it) => it.serialize(serializer),
            Self::ImplMembers(it) => it.serialize(serializer),
        }
    }
}
impl ImplBody {
    pub fn as_impl_entry(&self) -> Option<&ImplEntry> {
        match &self {
            Self::ImplEntry(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_impl_members(&self) -> Option<&ImplMembers> {
        match &self {
            Self::ImplMembers(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ImplMember {
    AssocTypeDecl(AssocTypeDecl),
    BogusImplMember(BogusImplMember),
    FunDecl(FunDecl),
}
impl Serialize for ImplMember {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::AssocTypeDecl(it) => it.serialize(serializer),
            Self::BogusImplMember(it) => it.serialize(serializer),
            Self::FunDecl(it) => it.serialize(serializer),
        }
    }
}
impl ImplMember {
    pub fn as_assoc_type_decl(&self) -> Option<&AssocTypeDecl> {
        match &self {
            Self::AssocTypeDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_bogus_impl_member(&self) -> Option<&BogusImplMember> {
        match &self {
            Self::BogusImplMember(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_fun_decl(&self) -> Option<&FunDecl> {
        match &self {
            Self::FunDecl(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Literal {
    BoolLiteral(BoolLiteral),
    IntLiteral(IntLiteral),
    StringLiteral(StringLiteral),
}
impl Serialize for Literal {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::BoolLiteral(it) => it.serialize(serializer),
            Self::IntLiteral(it) => it.serialize(serializer),
            Self::StringLiteral(it) => it.serialize(serializer),
        }
    }
}
impl Literal {
    pub fn as_bool_literal(&self) -> Option<&BoolLiteral> {
        match &self {
            Self::BoolLiteral(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_int_literal(&self) -> Option<&IntLiteral> {
        match &self {
            Self::IntLiteral(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_string_literal(&self) -> Option<&StringLiteral> {
        match &self {
            Self::StringLiteral(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ModuleItem {
    AdtDecl(AdtDecl),
    BogusDecl(BogusDecl),
    ClassDecl(ClassDecl),
    FunDecl(FunDecl),
    ImplDecl(ImplDecl),
    TypeAliasDecl(TypeAliasDecl),
    UseDecl(UseDecl),
}
impl Serialize for ModuleItem {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::AdtDecl(it) => it.serialize(serializer),
            Self::BogusDecl(it) => it.serialize(serializer),
            Self::ClassDecl(it) => it.serialize(serializer),
            Self::FunDecl(it) => it.serialize(serializer),
            Self::ImplDecl(it) => it.serialize(serializer),
            Self::TypeAliasDecl(it) => it.serialize(serializer),
            Self::UseDecl(it) => it.serialize(serializer),
        }
    }
}
impl ModuleItem {
    pub fn as_adt_decl(&self) -> Option<&AdtDecl> {
        match &self {
            Self::AdtDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_bogus_decl(&self) -> Option<&BogusDecl> {
        match &self {
            Self::BogusDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_class_decl(&self) -> Option<&ClassDecl> {
        match &self {
            Self::ClassDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_fun_decl(&self) -> Option<&FunDecl> {
        match &self {
            Self::FunDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_impl_decl(&self) -> Option<&ImplDecl> {
        match &self {
            Self::ImplDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_type_alias_decl(&self) -> Option<&TypeAliasDecl> {
        match &self {
            Self::TypeAliasDecl(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_use_decl(&self) -> Option<&UseDecl> {
        match &self {
            Self::UseDecl(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Pat {
    BogusPat(BogusPat),
    ConstructorPat(ConstructorPat),
    LiteralPat(LiteralPat),
    ParenPat(ParenPat),
    PathPat(PathPat),
    WildcardPat(WildcardPat),
}
impl Serialize for Pat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::BogusPat(it) => it.serialize(serializer),
            Self::ConstructorPat(it) => it.serialize(serializer),
            Self::LiteralPat(it) => it.serialize(serializer),
            Self::ParenPat(it) => it.serialize(serializer),
            Self::PathPat(it) => it.serialize(serializer),
            Self::WildcardPat(it) => it.serialize(serializer),
        }
    }
}
impl Pat {
    pub fn as_bogus_pat(&self) -> Option<&BogusPat> {
        match &self {
            Self::BogusPat(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_constructor_pat(&self) -> Option<&ConstructorPat> {
        match &self {
            Self::ConstructorPat(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_literal_pat(&self) -> Option<&LiteralPat> {
        match &self {
            Self::LiteralPat(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_paren_pat(&self) -> Option<&ParenPat> {
        match &self {
            Self::ParenPat(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_path_pat(&self) -> Option<&PathPat> {
        match &self {
            Self::PathPat(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_wildcard_pat(&self) -> Option<&WildcardPat> {
        match &self {
            Self::WildcardPat(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum PathRoot {
    Name(Name),
    Project(Project),
}
impl Serialize for PathRoot {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Name(it) => it.serialize(serializer),
            Self::Project(it) => it.serialize(serializer),
        }
    }
}
impl PathRoot {
    pub fn as_name(&self) -> Option<&Name> {
        match &self {
            Self::Name(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_project(&self) -> Option<&Project> {
        match &self {
            Self::Project(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum PatternArgument {
    NamedPatternArgument(NamedPatternArgument),
    Pat(Pat),
}
impl Serialize for PatternArgument {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::NamedPatternArgument(it) => it.serialize(serializer),
            Self::Pat(it) => it.serialize(serializer),
        }
    }
}
impl PatternArgument {
    pub fn as_named_pattern_argument(&self) -> Option<&NamedPatternArgument> {
        match &self {
            Self::NamedPatternArgument(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_pat(&self) -> Option<&Pat> {
        match &self {
            Self::Pat(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum RequiredFormula {
    RequiredConjunction(RequiredConjunction),
    RequiredDisjunction(RequiredDisjunction),
    RequiredGroup(RequiredGroup),
    RequiredName(RequiredName),
}
impl Serialize for RequiredFormula {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::RequiredConjunction(it) => it.serialize(serializer),
            Self::RequiredDisjunction(it) => it.serialize(serializer),
            Self::RequiredGroup(it) => it.serialize(serializer),
            Self::RequiredName(it) => it.serialize(serializer),
        }
    }
}
impl RequiredFormula {
    pub fn as_required_conjunction(&self) -> Option<&RequiredConjunction> {
        match &self {
            Self::RequiredConjunction(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_required_disjunction(&self) -> Option<&RequiredDisjunction> {
        match &self {
            Self::RequiredDisjunction(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_required_group(&self) -> Option<&RequiredGroup> {
        match &self {
            Self::RequiredGroup(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_required_name(&self) -> Option<&RequiredName> {
        match &self {
            Self::RequiredName(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Type {
    ArrowType(ArrowType),
    BogusType(BogusType),
    ImplType(ImplType),
    InferType(InferType),
    ParenType(ParenType),
    PathType(PathType),
    TypeLambda(TypeLambda),
}
impl Serialize for Type {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::ArrowType(it) => it.serialize(serializer),
            Self::BogusType(it) => it.serialize(serializer),
            Self::ImplType(it) => it.serialize(serializer),
            Self::InferType(it) => it.serialize(serializer),
            Self::ParenType(it) => it.serialize(serializer),
            Self::PathType(it) => it.serialize(serializer),
            Self::TypeLambda(it) => it.serialize(serializer),
        }
    }
}
impl Type {
    pub fn as_arrow_type(&self) -> Option<&ArrowType> {
        match &self {
            Self::ArrowType(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_bogus_type(&self) -> Option<&BogusType> {
        match &self {
            Self::BogusType(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_impl_type(&self) -> Option<&ImplType> {
        match &self {
            Self::ImplType(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_infer_type(&self) -> Option<&InferType> {
        match &self {
            Self::InferType(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_paren_type(&self) -> Option<&ParenType> {
        match &self {
            Self::ParenType(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_path_type(&self) -> Option<&PathType> {
        match &self {
            Self::PathType(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_type_lambda(&self) -> Option<&TypeLambda> {
        match &self {
            Self::TypeLambda(item) => Some(item),
            _ => None,
        }
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum UseGroupItem {
    BogusUseGroupItem(BogusUseGroupItem),
    UseSelf(UseSelf),
    UseTree(UseTree),
}
impl Serialize for UseGroupItem {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::BogusUseGroupItem(it) => it.serialize(serializer),
            Self::UseSelf(it) => it.serialize(serializer),
            Self::UseTree(it) => it.serialize(serializer),
        }
    }
}
impl UseGroupItem {
    pub fn as_bogus_use_group_item(&self) -> Option<&BogusUseGroupItem> {
        match &self {
            Self::BogusUseGroupItem(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_use_self(&self) -> Option<&UseSelf> {
        match &self {
            Self::UseSelf(item) => Some(item),
            _ => None,
        }
    }
    pub fn as_use_tree(&self) -> Option<&UseTree> {
        match &self {
            Self::UseTree(item) => Some(item),
            _ => None,
        }
    }
}
impl AstNode for AdtConstructors {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ADT_CONSTRUCTORS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ADT_CONSTRUCTORS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for AdtConstructors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("AdtConstructors")
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field(
                    "bitwise_or_token",
                    &support::DebugOptionalElement(self.bitwise_or_token()),
                )
                .field("constructors", &self.constructors())
                .finish()
        } else {
            f.debug_struct("AdtConstructors").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<AdtConstructors> for SyntaxNode {
    fn from(n: AdtConstructors) -> Self {
        n.syntax
    }
}
impl From<AdtConstructors> for SyntaxElement {
    fn from(n: AdtConstructors) -> Self {
        n.syntax.into()
    }
}
impl AstNode for AdtDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ADT_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ADT_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for AdtDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("AdtDecl")
                .field("attributes", &self.attributes())
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field("data_token", &support::DebugSyntaxResult(self.data_token()))
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "parameters",
                    &support::DebugOptionalElement(self.parameters()),
                )
                .field("fields", &support::DebugOptionalElement(self.fields()))
                .field(
                    "constructors",
                    &support::DebugOptionalElement(self.constructors()),
                )
                .field("deriving", &support::DebugOptionalElement(self.deriving()))
                .finish()
        } else {
            f.debug_struct("AdtDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<AdtDecl> for SyntaxNode {
    fn from(n: AdtDecl) -> Self {
        n.syntax
    }
}
impl From<AdtDecl> for SyntaxElement {
    fn from(n: AdtDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for AdtFields {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ADT_FIELDS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ADT_FIELDS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for AdtFields {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("AdtFields")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("fields", &self.fields())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("AdtFields").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<AdtFields> for SyntaxNode {
    fn from(n: AdtFields) -> Self {
        n.syntax
    }
}
impl From<AdtFields> for SyntaxElement {
    fn from(n: AdtFields) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ArrowParameter {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ARROW_PARAMETER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ARROW_PARAMETER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ArrowParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ArrowParameter")
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("ArrowParameter").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ArrowParameter> for SyntaxNode {
    fn from(n: ArrowParameter) -> Self {
        n.syntax
    }
}
impl From<ArrowParameter> for SyntaxElement {
    fn from(n: ArrowParameter) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ArrowType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ARROW_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ARROW_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ArrowType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ArrowType")
                .field("parameters", &support::DebugSyntaxResult(self.parameters()))
                .field(
                    "arrow_token",
                    &support::DebugSyntaxResult(self.arrow_token()),
                )
                .field("result", &support::DebugSyntaxResult(self.result()))
                .finish()
        } else {
            f.debug_struct("ArrowType").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ArrowType> for SyntaxNode {
    fn from(n: ArrowType) -> Self {
        n.syntax
    }
}
impl From<ArrowType> for SyntaxElement {
    fn from(n: ArrowType) -> Self {
        n.syntax.into()
    }
}
impl AstNode for AssocTypeDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ASSOC_TYPE_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ASSOC_TYPE_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for AssocTypeDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("AssocTypeDecl")
                .field("type_token", &support::DebugSyntaxResult(self.type_token()))
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "parameters",
                    &support::DebugOptionalElement(self.parameters()),
                )
                .field("equation", &support::DebugOptionalElement(self.equation()))
                .finish()
        } else {
            f.debug_struct("AssocTypeDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<AssocTypeDecl> for SyntaxNode {
    fn from(n: AssocTypeDecl) -> Self {
        n.syntax
    }
}
impl From<AssocTypeDecl> for SyntaxElement {
    fn from(n: AssocTypeDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for AssocTypeEquation {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ASSOC_TYPE_EQUATION as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ASSOC_TYPE_EQUATION
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for AssocTypeEquation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("AssocTypeEquation")
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("AssocTypeEquation").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<AssocTypeEquation> for SyntaxNode {
    fn from(n: AssocTypeEquation) -> Self {
        n.syntax
    }
}
impl From<AssocTypeEquation> for SyntaxElement {
    fn from(n: AssocTypeEquation) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Attribute {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ATTRIBUTE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ATTRIBUTE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Attribute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Attribute")
                .field("hash_token", &support::DebugSyntaxResult(self.hash_token()))
                .field(
                    "l_brack_token",
                    &support::DebugSyntaxResult(self.l_brack_token()),
                )
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "r_brack_token",
                    &support::DebugSyntaxResult(self.r_brack_token()),
                )
                .finish()
        } else {
            f.debug_struct("Attribute").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Attribute> for SyntaxNode {
    fn from(n: Attribute) -> Self {
        n.syntax
    }
}
impl From<Attribute> for SyntaxElement {
    fn from(n: Attribute) -> Self {
        n.syntax.into()
    }
}
impl AstNode for BinExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BIN_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BIN_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BinExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("BinExpr")
                .field("lhs", &support::DebugSyntaxResult(self.lhs()))
                .field(
                    "operator_token",
                    &support::DebugSyntaxResult(self.operator_token()),
                )
                .field("rhs", &support::DebugSyntaxResult(self.rhs()))
                .finish()
        } else {
            f.debug_struct("BinExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<BinExpr> for SyntaxNode {
    fn from(n: BinExpr) -> Self {
        n.syntax
    }
}
impl From<BinExpr> for SyntaxElement {
    fn from(n: BinExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for BoolLiteral {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOOL_LITERAL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOOL_LITERAL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BoolLiteral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("BoolLiteral")
                .field("value", &support::DebugSyntaxResult(self.value()))
                .finish()
        } else {
            f.debug_struct("BoolLiteral").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<BoolLiteral> for SyntaxNode {
    fn from(n: BoolLiteral) -> Self {
        n.syntax
    }
}
impl From<BoolLiteral> for SyntaxElement {
    fn from(n: BoolLiteral) -> Self {
        n.syntax.into()
    }
}
impl AstNode for CallExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CALL_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CALL_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for CallExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("CallExpr")
                .field("function", &support::DebugSyntaxResult(self.function()))
                .field(
                    "dictionaries",
                    &support::DebugOptionalElement(self.dictionaries()),
                )
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("arguments", &self.arguments())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("CallExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<CallExpr> for SyntaxNode {
    fn from(n: CallExpr) -> Self {
        n.syntax
    }
}
impl From<CallExpr> for SyntaxElement {
    fn from(n: CallExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ClassDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CLASS_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CLASS_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ClassDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ClassDecl")
                .field("attributes", &self.attributes())
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field(
                    "class_token",
                    &support::DebugSyntaxResult(self.class_token()),
                )
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "parameters",
                    &support::DebugOptionalElement(self.parameters()),
                )
                .field(
                    "superclasses",
                    &support::DebugOptionalElement(self.superclasses()),
                )
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("members", &self.members())
                .field("end_token", &support::DebugSyntaxResult(self.end_token()))
                .finish()
        } else {
            f.debug_struct("ClassDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ClassDecl> for SyntaxNode {
    fn from(n: ClassDecl) -> Self {
        n.syntax
    }
}
impl From<ClassDecl> for SyntaxElement {
    fn from(n: ClassDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ConstraintBinder {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRAINT_BINDER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRAINT_BINDER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ConstraintBinder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ConstraintBinder")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("ConstraintBinder").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ConstraintBinder> for SyntaxNode {
    fn from(n: ConstraintBinder) -> Self {
        n.syntax
    }
}
impl From<ConstraintBinder> for SyntaxElement {
    fn from(n: ConstraintBinder) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ConstraintEquation {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRAINT_EQUATION as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRAINT_EQUATION
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ConstraintEquation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ConstraintEquation")
                .field("lhs", &support::DebugSyntaxResult(self.lhs()))
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("rhs", &support::DebugSyntaxResult(self.rhs()))
                .finish()
        } else {
            f.debug_struct("ConstraintEquation").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ConstraintEquation> for SyntaxNode {
    fn from(n: ConstraintEquation) -> Self {
        n.syntax
    }
}
impl From<ConstraintEquation> for SyntaxElement {
    fn from(n: ConstraintEquation) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ConstraintList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRAINT_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRAINT_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ConstraintList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ConstraintList")
                .field(
                    "l_curly_token",
                    &support::DebugSyntaxResult(self.l_curly_token()),
                )
                .field("constraints", &self.constraints())
                .field(
                    "r_curly_token",
                    &support::DebugSyntaxResult(self.r_curly_token()),
                )
                .finish()
        } else {
            f.debug_struct("ConstraintList").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ConstraintList> for SyntaxNode {
    fn from(n: ConstraintList) -> Self {
        n.syntax
    }
}
impl From<ConstraintList> for SyntaxElement {
    fn from(n: ConstraintList) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Constructor {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRUCTOR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRUCTOR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Constructor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Constructor")
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field("fields", &support::DebugOptionalElement(self.fields()))
                .finish()
        } else {
            f.debug_struct("Constructor").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Constructor> for SyntaxNode {
    fn from(n: Constructor) -> Self {
        n.syntax
    }
}
impl From<Constructor> for SyntaxElement {
    fn from(n: Constructor) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ConstructorPat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRUCTOR_PAT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRUCTOR_PAT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ConstructorPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ConstructorPat")
                .field("path", &support::DebugSyntaxResult(self.path()))
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("arguments", &self.arguments())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("ConstructorPat").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ConstructorPat> for SyntaxNode {
    fn from(n: ConstructorPat) -> Self {
        n.syntax
    }
}
impl From<ConstructorPat> for SyntaxElement {
    fn from(n: ConstructorPat) -> Self {
        n.syntax.into()
    }
}
impl AstNode for DeriveEntry {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(DERIVE_ENTRY as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == DERIVE_ENTRY
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for DeriveEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("DeriveEntry")
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("class", &support::DebugSyntaxResult(self.class()))
                .field(
                    "constraints",
                    &support::DebugOptionalElement(self.constraints()),
                )
                .finish()
        } else {
            f.debug_struct("DeriveEntry").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<DeriveEntry> for SyntaxNode {
    fn from(n: DeriveEntry) -> Self {
        n.syntax
    }
}
impl From<DeriveEntry> for SyntaxElement {
    fn from(n: DeriveEntry) -> Self {
        n.syntax.into()
    }
}
impl AstNode for DerivingClause {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(DERIVING_CLAUSE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == DERIVING_CLAUSE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for DerivingClause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("DerivingClause")
                .field("keyword", &support::DebugSyntaxResult(self.keyword()))
                .field("entries", &self.entries())
                .finish()
        } else {
            f.debug_struct("DerivingClause").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<DerivingClause> for SyntaxNode {
    fn from(n: DerivingClause) -> Self {
        n.syntax
    }
}
impl From<DerivingClause> for SyntaxElement {
    fn from(n: DerivingClause) -> Self {
        n.syntax.into()
    }
}
impl AstNode for DictionaryEntryNamed {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(DICTIONARY_ENTRY_NAMED as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == DICTIONARY_ENTRY_NAMED
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for DictionaryEntryNamed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("DictionaryEntryNamed")
                .field("binder", &support::DebugSyntaxResult(self.binder()))
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("entry", &support::DebugSyntaxResult(self.entry()))
                .finish()
        } else {
            f.debug_struct("DictionaryEntryNamed").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<DictionaryEntryNamed> for SyntaxNode {
    fn from(n: DictionaryEntryNamed) -> Self {
        n.syntax
    }
}
impl From<DictionaryEntryNamed> for SyntaxElement {
    fn from(n: DictionaryEntryNamed) -> Self {
        n.syntax.into()
    }
}
impl AstNode for DictionaryList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(DICTIONARY_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == DICTIONARY_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for DictionaryList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("DictionaryList")
                .field(
                    "l_curly_token",
                    &support::DebugSyntaxResult(self.l_curly_token()),
                )
                .field("entries", &self.entries())
                .field(
                    "r_curly_token",
                    &support::DebugSyntaxResult(self.r_curly_token()),
                )
                .finish()
        } else {
            f.debug_struct("DictionaryList").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<DictionaryList> for SyntaxNode {
    fn from(n: DictionaryList) -> Self {
        n.syntax
    }
}
impl From<DictionaryList> for SyntaxElement {
    fn from(n: DictionaryList) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ElseBranch {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ELSE_BRANCH as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ELSE_BRANCH
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ElseBranch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ElseBranch")
                .field("else_token", &support::DebugSyntaxResult(self.else_token()))
                .field("expr", &support::DebugSyntaxResult(self.expr()))
                .finish()
        } else {
            f.debug_struct("ElseBranch").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ElseBranch> for SyntaxNode {
    fn from(n: ElseBranch) -> Self {
        n.syntax
    }
}
impl From<ElseBranch> for SyntaxElement {
    fn from(n: ElseBranch) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Entry {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = SyntaxKindSet::from_raw(RawSyntaxKind(ENTRY as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ENTRY
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Entry")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "type_args",
                    &support::DebugOptionalElement(self.type_args()),
                )
                .field(
                    "dictionaries",
                    &support::DebugOptionalElement(self.dictionaries()),
                )
                .finish()
        } else {
            f.debug_struct("Entry").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Entry> for SyntaxNode {
    fn from(n: Entry) -> Self {
        n.syntax
    }
}
impl From<Entry> for SyntaxElement {
    fn from(n: Entry) -> Self {
        n.syntax.into()
    }
}
impl AstNode for FieldExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(FIELD_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == FIELD_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for FieldExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("FieldExpr")
                .field("receiver", &support::DebugSyntaxResult(self.receiver()))
                .field("dot_token", &support::DebugSyntaxResult(self.dot_token()))
                .field("field", &support::DebugSyntaxResult(self.field()))
                .finish()
        } else {
            f.debug_struct("FieldExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<FieldExpr> for SyntaxNode {
    fn from(n: FieldExpr) -> Self {
        n.syntax
    }
}
impl From<FieldExpr> for SyntaxElement {
    fn from(n: FieldExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for FunBody {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(FUN_BODY as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == FUN_BODY
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for FunBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("FunBody")
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("expr", &support::DebugSyntaxResult(self.expr()))
                .finish()
        } else {
            f.debug_struct("FunBody").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<FunBody> for SyntaxNode {
    fn from(n: FunBody) -> Self {
        n.syntax
    }
}
impl From<FunBody> for SyntaxElement {
    fn from(n: FunBody) -> Self {
        n.syntax.into()
    }
}
impl AstNode for FunDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(FUN_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == FUN_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for FunDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("FunDecl")
                .field("attributes", &self.attributes())
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field("fun_token", &support::DebugSyntaxResult(self.fun_token()))
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "type_parameters",
                    &support::DebugOptionalElement(self.type_parameters()),
                )
                .field(
                    "constraints",
                    &support::DebugOptionalElement(self.constraints()),
                )
                .field("parameters", &support::DebugSyntaxResult(self.parameters()))
                .field(
                    "return_type_annotation",
                    &support::DebugOptionalElement(self.return_type_annotation()),
                )
                .field("body", &support::DebugOptionalElement(self.body()))
                .finish()
        } else {
            f.debug_struct("FunDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<FunDecl> for SyntaxNode {
    fn from(n: FunDecl) -> Self {
        n.syntax
    }
}
impl From<FunDecl> for SyntaxElement {
    fn from(n: FunDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for FunReturnTypeAnnotation {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(FUN_RETURN_TYPE_ANNOTATION as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == FUN_RETURN_TYPE_ANNOTATION
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for FunReturnTypeAnnotation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("FunReturnTypeAnnotation")
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field(
                    "return_type",
                    &support::DebugSyntaxResult(self.return_type()),
                )
                .finish()
        } else {
            f.debug_struct("FunReturnTypeAnnotation").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<FunReturnTypeAnnotation> for SyntaxNode {
    fn from(n: FunReturnTypeAnnotation) -> Self {
        n.syntax
    }
}
impl From<FunReturnTypeAnnotation> for SyntaxElement {
    fn from(n: FunReturnTypeAnnotation) -> Self {
        n.syntax.into()
    }
}
impl AstNode for IfArm {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = SyntaxKindSet::from_raw(RawSyntaxKind(IF_ARM as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IF_ARM
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for IfArm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("IfArm")
                .field("elif_token", &support::DebugSyntaxResult(self.elif_token()))
                .field("condition", &support::DebugSyntaxResult(self.condition()))
                .field("then_token", &support::DebugSyntaxResult(self.then_token()))
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("IfArm").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<IfArm> for SyntaxNode {
    fn from(n: IfArm) -> Self {
        n.syntax
    }
}
impl From<IfArm> for SyntaxElement {
    fn from(n: IfArm) -> Self {
        n.syntax.into()
    }
}
impl AstNode for IfExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IF_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IF_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for IfExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("IfExpr")
                .field("if_token", &support::DebugSyntaxResult(self.if_token()))
                .field("condition", &support::DebugSyntaxResult(self.condition()))
                .field("then_token", &support::DebugSyntaxResult(self.then_token()))
                .field(
                    "then_branch",
                    &support::DebugSyntaxResult(self.then_branch()),
                )
                .field("arms", &self.arms())
                .field(
                    "else_branch",
                    &support::DebugOptionalElement(self.else_branch()),
                )
                .finish()
        } else {
            f.debug_struct("IfExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<IfExpr> for SyntaxNode {
    fn from(n: IfExpr) -> Self {
        n.syntax
    }
}
impl From<IfExpr> for SyntaxElement {
    fn from(n: IfExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ImplDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IMPL_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IMPL_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ImplDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ImplDecl")
                .field("attributes", &self.attributes())
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field(
                    "explicit_token",
                    &support::DebugOptionalElement(self.explicit_token()),
                )
                .field("impl_token", &support::DebugSyntaxResult(self.impl_token()))
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "parameters",
                    &support::DebugOptionalElement(self.parameters()),
                )
                .field(
                    "constraints",
                    &support::DebugOptionalElement(self.constraints()),
                )
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("head", &support::DebugSyntaxResult(self.head()))
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("ImplDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ImplDecl> for SyntaxNode {
    fn from(n: ImplDecl) -> Self {
        n.syntax
    }
}
impl From<ImplDecl> for SyntaxElement {
    fn from(n: ImplDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ImplEntry {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IMPL_ENTRY as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IMPL_ENTRY
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ImplEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ImplEntry")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "type_args",
                    &support::DebugOptionalElement(self.type_args()),
                )
                .field(
                    "dictionaries",
                    &support::DebugOptionalElement(self.dictionaries()),
                )
                .finish()
        } else {
            f.debug_struct("ImplEntry").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ImplEntry> for SyntaxNode {
    fn from(n: ImplEntry) -> Self {
        n.syntax
    }
}
impl From<ImplEntry> for SyntaxElement {
    fn from(n: ImplEntry) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ImplMembers {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IMPL_MEMBERS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IMPL_MEMBERS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ImplMembers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ImplMembers")
                .field("members", &self.members())
                .field("end_token", &support::DebugSyntaxResult(self.end_token()))
                .finish()
        } else {
            f.debug_struct("ImplMembers").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ImplMembers> for SyntaxNode {
    fn from(n: ImplMembers) -> Self {
        n.syntax
    }
}
impl From<ImplMembers> for SyntaxElement {
    fn from(n: ImplMembers) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ImplType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IMPL_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IMPL_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ImplType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ImplType")
                .field("impl_token", &support::DebugSyntaxResult(self.impl_token()))
                .field("bound", &support::DebugSyntaxResult(self.bound()))
                .finish()
        } else {
            f.debug_struct("ImplType").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ImplType> for SyntaxNode {
    fn from(n: ImplType) -> Self {
        n.syntax
    }
}
impl From<ImplType> for SyntaxElement {
    fn from(n: ImplType) -> Self {
        n.syntax.into()
    }
}
impl AstNode for InferType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(INFER_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == INFER_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for InferType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("InferType")
                .field(
                    "underscore_token",
                    &support::DebugSyntaxResult(self.underscore_token()),
                )
                .finish()
        } else {
            f.debug_struct("InferType").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<InferType> for SyntaxNode {
    fn from(n: InferType) -> Self {
        n.syntax
    }
}
impl From<InferType> for SyntaxElement {
    fn from(n: InferType) -> Self {
        n.syntax.into()
    }
}
impl AstNode for IntLiteral {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(INT_LITERAL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == INT_LITERAL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for IntLiteral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("IntLiteral")
                .field(
                    "value_token",
                    &support::DebugSyntaxResult(self.value_token()),
                )
                .finish()
        } else {
            f.debug_struct("IntLiteral").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<IntLiteral> for SyntaxNode {
    fn from(n: IntLiteral) -> Self {
        n.syntax
    }
}
impl From<IntLiteral> for SyntaxElement {
    fn from(n: IntLiteral) -> Self {
        n.syntax.into()
    }
}
impl AstNode for LambdaExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(LAMBDA_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == LAMBDA_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for LambdaExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("LambdaExpr")
                .field("fn_token", &support::DebugSyntaxResult(self.fn_token()))
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("parameters", &self.parameters())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .field(
                    "fat_arrow_token",
                    &support::DebugSyntaxResult(self.fat_arrow_token()),
                )
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("LambdaExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<LambdaExpr> for SyntaxNode {
    fn from(n: LambdaExpr) -> Self {
        n.syntax
    }
}
impl From<LambdaExpr> for SyntaxElement {
    fn from(n: LambdaExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for LetExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(LET_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == LET_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for LetExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("LetExpr")
                .field("let_token", &support::DebugSyntaxResult(self.let_token()))
                .field("pat", &support::DebugSyntaxResult(self.pat()))
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("expr", &support::DebugSyntaxResult(self.expr()))
                .field("in_token", &support::DebugSyntaxResult(self.in_token()))
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("LetExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<LetExpr> for SyntaxNode {
    fn from(n: LetExpr) -> Self {
        n.syntax
    }
}
impl From<LetExpr> for SyntaxElement {
    fn from(n: LetExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for LiteralPat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(LITERAL_PAT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == LITERAL_PAT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for LiteralPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("LiteralPat")
                .field("literal", &support::DebugSyntaxResult(self.literal()))
                .finish()
        } else {
            f.debug_struct("LiteralPat").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<LiteralPat> for SyntaxNode {
    fn from(n: LiteralPat) -> Self {
        n.syntax
    }
}
impl From<LiteralPat> for SyntaxElement {
    fn from(n: LiteralPat) -> Self {
        n.syntax.into()
    }
}
impl AstNode for LocalExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(LOCAL_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == LOCAL_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for LocalExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("LocalExpr")
                .field(
                    "local_token",
                    &support::DebugSyntaxResult(self.local_token()),
                )
                .field("items", &self.items())
                .field("in_token", &support::DebugSyntaxResult(self.in_token()))
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("LocalExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<LocalExpr> for SyntaxNode {
    fn from(n: LocalExpr) -> Self {
        n.syntax
    }
}
impl From<LocalExpr> for SyntaxElement {
    fn from(n: LocalExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for MatchArm {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(MATCH_ARM as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == MATCH_ARM
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for MatchArm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("MatchArm")
                .field(
                    "bitwise_or_token",
                    &support::DebugOptionalElement(self.bitwise_or_token()),
                )
                .field("pat", &support::DebugSyntaxResult(self.pat()))
                .field(
                    "fat_arrow_token",
                    &support::DebugSyntaxResult(self.fat_arrow_token()),
                )
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("MatchArm").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<MatchArm> for SyntaxNode {
    fn from(n: MatchArm) -> Self {
        n.syntax
    }
}
impl From<MatchArm> for SyntaxElement {
    fn from(n: MatchArm) -> Self {
        n.syntax.into()
    }
}
impl AstNode for MatchExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(MATCH_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == MATCH_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for MatchExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("MatchExpr")
                .field(
                    "match_token",
                    &support::DebugSyntaxResult(self.match_token()),
                )
                .field("scrutinee", &support::DebugSyntaxResult(self.scrutinee()))
                .field("with_token", &support::DebugSyntaxResult(self.with_token()))
                .field("arms", &self.arms())
                .field("end_token", &support::DebugSyntaxResult(self.end_token()))
                .finish()
        } else {
            f.debug_struct("MatchExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<MatchExpr> for SyntaxNode {
    fn from(n: MatchExpr) -> Self {
        n.syntax
    }
}
impl From<MatchExpr> for SyntaxElement {
    fn from(n: MatchExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ModulePreamble {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(MODULE_PREAMBLE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == MODULE_PREAMBLE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ModulePreamble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ModulePreamble")
                .field("attributes", &self.attributes())
                .field(
                    "module_token",
                    &support::DebugSyntaxResult(self.module_token()),
                )
                .field("name", &support::DebugSyntaxResult(self.name()))
                .finish()
        } else {
            f.debug_struct("ModulePreamble").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ModulePreamble> for SyntaxNode {
    fn from(n: ModulePreamble) -> Self {
        n.syntax
    }
}
impl From<ModulePreamble> for SyntaxElement {
    fn from(n: ModulePreamble) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ModuleRoot {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(MODULE_ROOT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == MODULE_ROOT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ModuleRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ModuleRoot")
                .field(
                    "bom_token",
                    &support::DebugOptionalElement(self.bom_token()),
                )
                .field("preamble", &support::DebugOptionalElement(self.preamble()))
                .field("items", &self.items())
                .field("eof_token", &support::DebugSyntaxResult(self.eof_token()))
                .finish()
        } else {
            f.debug_struct("ModuleRoot").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ModuleRoot> for SyntaxNode {
    fn from(n: ModuleRoot) -> Self {
        n.syntax
    }
}
impl From<ModuleRoot> for SyntaxElement {
    fn from(n: ModuleRoot) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Name {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = SyntaxKindSet::from_raw(RawSyntaxKind(NAME as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == NAME
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Name")
                .field(
                    "value_token",
                    &support::DebugSyntaxResult(self.value_token()),
                )
                .finish()
        } else {
            f.debug_struct("Name").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Name> for SyntaxNode {
    fn from(n: Name) -> Self {
        n.syntax
    }
}
impl From<Name> for SyntaxElement {
    fn from(n: Name) -> Self {
        n.syntax.into()
    }
}
impl AstNode for NamedField {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(NAMED_FIELD as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == NAMED_FIELD
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for NamedField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("NamedField")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("NamedField").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<NamedField> for SyntaxNode {
    fn from(n: NamedField) -> Self {
        n.syntax
    }
}
impl From<NamedField> for SyntaxElement {
    fn from(n: NamedField) -> Self {
        n.syntax.into()
    }
}
impl AstNode for NamedPatternArgument {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(NAMED_PATTERN_ARGUMENT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == NAMED_PATTERN_ARGUMENT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for NamedPatternArgument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("NamedPatternArgument")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("pat", &support::DebugSyntaxResult(self.pat()))
                .finish()
        } else {
            f.debug_struct("NamedPatternArgument").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<NamedPatternArgument> for SyntaxNode {
    fn from(n: NamedPatternArgument) -> Self {
        n.syntax
    }
}
impl From<NamedPatternArgument> for SyntaxElement {
    fn from(n: NamedPatternArgument) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Parameter {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PARAMETER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PARAMETER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Parameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Parameter")
                .field("pat", &support::DebugSyntaxResult(self.pat()))
                .field(
                    "type_annotation",
                    &support::DebugOptionalElement(self.type_annotation()),
                )
                .finish()
        } else {
            f.debug_struct("Parameter").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Parameter> for SyntaxNode {
    fn from(n: Parameter) -> Self {
        n.syntax
    }
}
impl From<Parameter> for SyntaxElement {
    fn from(n: Parameter) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Parameters {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PARAMETERS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PARAMETERS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Parameters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Parameters")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("items", &self.items())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("Parameters").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Parameters> for SyntaxNode {
    fn from(n: Parameters) -> Self {
        n.syntax
    }
}
impl From<Parameters> for SyntaxElement {
    fn from(n: Parameters) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ParenExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PAREN_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PAREN_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ParenExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ParenExpr")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("expr", &support::DebugSyntaxResult(self.expr()))
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("ParenExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ParenExpr> for SyntaxNode {
    fn from(n: ParenExpr) -> Self {
        n.syntax
    }
}
impl From<ParenExpr> for SyntaxElement {
    fn from(n: ParenExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ParenPat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PAREN_PAT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PAREN_PAT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ParenPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ParenPat")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("pat", &support::DebugSyntaxResult(self.pat()))
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("ParenPat").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ParenPat> for SyntaxNode {
    fn from(n: ParenPat) -> Self {
        n.syntax
    }
}
impl From<ParenPat> for SyntaxElement {
    fn from(n: ParenPat) -> Self {
        n.syntax.into()
    }
}
impl AstNode for ParenType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PAREN_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PAREN_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for ParenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("ParenType")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("items", &self.items())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("ParenType").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<ParenType> for SyntaxNode {
    fn from(n: ParenType) -> Self {
        n.syntax
    }
}
impl From<ParenType> for SyntaxElement {
    fn from(n: ParenType) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Path {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = SyntaxKindSet::from_raw(RawSyntaxKind(PATH as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATH
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Path {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Path")
                .field(
                    "qualifier",
                    &support::DebugOptionalElement(self.qualifier()),
                )
                .field("segment", &support::DebugSyntaxResult(self.segment()))
                .finish()
        } else {
            f.debug_struct("Path").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Path> for SyntaxNode {
    fn from(n: Path) -> Self {
        n.syntax
    }
}
impl From<Path> for SyntaxElement {
    fn from(n: Path) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PathExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PATH_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATH_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PathExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PathExpr")
                .field("path", &support::DebugSyntaxResult(self.path()))
                .finish()
        } else {
            f.debug_struct("PathExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PathExpr> for SyntaxNode {
    fn from(n: PathExpr) -> Self {
        n.syntax
    }
}
impl From<PathExpr> for SyntaxElement {
    fn from(n: PathExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PathPat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PATH_PAT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATH_PAT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PathPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PathPat")
                .field("path", &support::DebugSyntaxResult(self.path()))
                .finish()
        } else {
            f.debug_struct("PathPat").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PathPat> for SyntaxNode {
    fn from(n: PathPat) -> Self {
        n.syntax
    }
}
impl From<PathPat> for SyntaxElement {
    fn from(n: PathPat) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PathQualifier {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PATH_QUALIFIER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATH_QUALIFIER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PathQualifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PathQualifier")
                .field("path", &support::DebugSyntaxResult(self.path()))
                .field(
                    "double_colon_token",
                    &support::DebugSyntaxResult(self.double_colon_token()),
                )
                .finish()
        } else {
            f.debug_struct("PathQualifier").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PathQualifier> for SyntaxNode {
    fn from(n: PathQualifier) -> Self {
        n.syntax
    }
}
impl From<PathQualifier> for SyntaxElement {
    fn from(n: PathQualifier) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PathSegment {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PATH_SEGMENT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATH_SEGMENT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PathSegment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PathSegment")
                .field("root", &support::DebugSyntaxResult(self.root()))
                .field(
                    "type_args",
                    &support::DebugOptionalElement(self.type_args()),
                )
                .finish()
        } else {
            f.debug_struct("PathSegment").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PathSegment> for SyntaxNode {
    fn from(n: PathSegment) -> Self {
        n.syntax
    }
}
impl From<PathSegment> for SyntaxElement {
    fn from(n: PathSegment) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PathType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PATH_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATH_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PathType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PathType")
                .field("path", &support::DebugSyntaxResult(self.path()))
                .finish()
        } else {
            f.debug_struct("PathType").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PathType> for SyntaxNode {
    fn from(n: PathType) -> Self {
        n.syntax
    }
}
impl From<PathType> for SyntaxElement {
    fn from(n: PathType) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PipeExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PIPE_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PIPE_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PipeExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PipeExpr")
                .field("lhs", &support::DebugSyntaxResult(self.lhs()))
                .field("pipe_token", &support::DebugSyntaxResult(self.pipe_token()))
                .field("step", &support::DebugSyntaxResult(self.step()))
                .finish()
        } else {
            f.debug_struct("PipeExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PipeExpr> for SyntaxNode {
    fn from(n: PipeExpr) -> Self {
        n.syntax
    }
}
impl From<PipeExpr> for SyntaxElement {
    fn from(n: PipeExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PlaceholderExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PLACEHOLDER_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PLACEHOLDER_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PlaceholderExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PlaceholderExpr")
                .field(
                    "underscore_token",
                    &support::DebugSyntaxResult(self.underscore_token()),
                )
                .finish()
        } else {
            f.debug_struct("PlaceholderExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PlaceholderExpr> for SyntaxNode {
    fn from(n: PlaceholderExpr) -> Self {
        n.syntax
    }
}
impl From<PlaceholderExpr> for SyntaxElement {
    fn from(n: PlaceholderExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for PositionalField {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(POSITIONAL_FIELD as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == POSITIONAL_FIELD
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for PositionalField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("PositionalField")
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("PositionalField").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<PositionalField> for SyntaxNode {
    fn from(n: PositionalField) -> Self {
        n.syntax
    }
}
impl From<PositionalField> for SyntaxElement {
    fn from(n: PositionalField) -> Self {
        n.syntax.into()
    }
}
impl AstNode for Project {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PROJECT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PROJECT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("Project")
                .field(
                    "project_token",
                    &support::DebugSyntaxResult(self.project_token()),
                )
                .finish()
        } else {
            f.debug_struct("Project").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<Project> for SyntaxNode {
    fn from(n: Project) -> Self {
        n.syntax
    }
}
impl From<Project> for SyntaxElement {
    fn from(n: Project) -> Self {
        n.syntax.into()
    }
}
impl AstNode for RequiredConjunction {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(REQUIRED_CONJUNCTION as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == REQUIRED_CONJUNCTION
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for RequiredConjunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("RequiredConjunction")
                .field("lhs", &support::DebugSyntaxResult(self.lhs()))
                .field(
                    "comma_token",
                    &support::DebugSyntaxResult(self.comma_token()),
                )
                .field("rhs", &support::DebugSyntaxResult(self.rhs()))
                .finish()
        } else {
            f.debug_struct("RequiredConjunction").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<RequiredConjunction> for SyntaxNode {
    fn from(n: RequiredConjunction) -> Self {
        n.syntax
    }
}
impl From<RequiredConjunction> for SyntaxElement {
    fn from(n: RequiredConjunction) -> Self {
        n.syntax.into()
    }
}
impl AstNode for RequiredDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(REQUIRED_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == REQUIRED_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for RequiredDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("RequiredDecl")
                .field(
                    "required_token",
                    &support::DebugSyntaxResult(self.required_token()),
                )
                .field("formula", &support::DebugSyntaxResult(self.formula()))
                .finish()
        } else {
            f.debug_struct("RequiredDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<RequiredDecl> for SyntaxNode {
    fn from(n: RequiredDecl) -> Self {
        n.syntax
    }
}
impl From<RequiredDecl> for SyntaxElement {
    fn from(n: RequiredDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for RequiredDisjunction {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(REQUIRED_DISJUNCTION as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == REQUIRED_DISJUNCTION
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for RequiredDisjunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("RequiredDisjunction")
                .field("lhs", &support::DebugSyntaxResult(self.lhs()))
                .field(
                    "bitwise_or_token",
                    &support::DebugSyntaxResult(self.bitwise_or_token()),
                )
                .field("rhs", &support::DebugSyntaxResult(self.rhs()))
                .finish()
        } else {
            f.debug_struct("RequiredDisjunction").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<RequiredDisjunction> for SyntaxNode {
    fn from(n: RequiredDisjunction) -> Self {
        n.syntax
    }
}
impl From<RequiredDisjunction> for SyntaxElement {
    fn from(n: RequiredDisjunction) -> Self {
        n.syntax.into()
    }
}
impl AstNode for RequiredGroup {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(REQUIRED_GROUP as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == REQUIRED_GROUP
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for RequiredGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("RequiredGroup")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("formula", &support::DebugSyntaxResult(self.formula()))
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("RequiredGroup").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<RequiredGroup> for SyntaxNode {
    fn from(n: RequiredGroup) -> Self {
        n.syntax
    }
}
impl From<RequiredGroup> for SyntaxElement {
    fn from(n: RequiredGroup) -> Self {
        n.syntax.into()
    }
}
impl AstNode for RequiredName {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(REQUIRED_NAME as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == REQUIRED_NAME
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for RequiredName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("RequiredName")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .finish()
        } else {
            f.debug_struct("RequiredName").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<RequiredName> for SyntaxNode {
    fn from(n: RequiredName) -> Self {
        n.syntax
    }
}
impl From<RequiredName> for SyntaxElement {
    fn from(n: RequiredName) -> Self {
        n.syntax.into()
    }
}
impl AstNode for StringLiteral {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(STRING_LITERAL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == STRING_LITERAL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for StringLiteral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("StringLiteral")
                .field(
                    "value_token",
                    &support::DebugSyntaxResult(self.value_token()),
                )
                .finish()
        } else {
            f.debug_struct("StringLiteral").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<StringLiteral> for SyntaxNode {
    fn from(n: StringLiteral) -> Self {
        n.syntax
    }
}
impl From<StringLiteral> for SyntaxElement {
    fn from(n: StringLiteral) -> Self {
        n.syntax.into()
    }
}
impl AstNode for SuperclassList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(SUPERCLASS_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SUPERCLASS_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for SuperclassList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("SuperclassList")
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("types", &self.types())
                .finish()
        } else {
            f.debug_struct("SuperclassList").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<SuperclassList> for SyntaxNode {
    fn from(n: SuperclassList) -> Self {
        n.syntax
    }
}
impl From<SuperclassList> for SyntaxElement {
    fn from(n: SuperclassList) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TupleType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TUPLE_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TUPLE_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TupleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TupleType")
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("items", &self.items())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("TupleType").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TupleType> for SyntaxNode {
    fn from(n: TupleType) -> Self {
        n.syntax
    }
}
impl From<TupleType> for SyntaxElement {
    fn from(n: TupleType) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeAliasDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_ALIAS_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_ALIAS_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeAliasDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeAliasDecl")
                .field("attributes", &self.attributes())
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field("type_token", &support::DebugSyntaxResult(self.type_token()))
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field(
                    "parameters",
                    &support::DebugOptionalElement(self.parameters()),
                )
                .field("eq_token", &support::DebugSyntaxResult(self.eq_token()))
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("TypeAliasDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeAliasDecl> for SyntaxNode {
    fn from(n: TypeAliasDecl) -> Self {
        n.syntax
    }
}
impl From<TypeAliasDecl> for SyntaxElement {
    fn from(n: TypeAliasDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeAnnotation {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_ANNOTATION as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_ANNOTATION
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeAnnotation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeAnnotation")
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("ty", &support::DebugSyntaxResult(self.ty()))
                .finish()
        } else {
            f.debug_struct("TypeAnnotation").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeAnnotation> for SyntaxNode {
    fn from(n: TypeAnnotation) -> Self {
        n.syntax
    }
}
impl From<TypeAnnotation> for SyntaxElement {
    fn from(n: TypeAnnotation) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeArgs {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_ARGS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_ARGS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeArgs")
                .field(
                    "l_brack_token",
                    &support::DebugSyntaxResult(self.l_brack_token()),
                )
                .field("type_arg_list", &self.type_arg_list())
                .field(
                    "r_brack_token",
                    &support::DebugSyntaxResult(self.r_brack_token()),
                )
                .finish()
        } else {
            f.debug_struct("TypeArgs").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeArgs> for SyntaxNode {
    fn from(n: TypeArgs) -> Self {
        n.syntax
    }
}
impl From<TypeArgs> for SyntaxElement {
    fn from(n: TypeArgs) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeLambda {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_LAMBDA as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_LAMBDA
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeLambda {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeLambda")
                .field("fn_token", &support::DebugSyntaxResult(self.fn_token()))
                .field("parameters", &support::DebugSyntaxResult(self.parameters()))
                .field(
                    "fat_arrow_token",
                    &support::DebugSyntaxResult(self.fat_arrow_token()),
                )
                .field("body", &support::DebugSyntaxResult(self.body()))
                .finish()
        } else {
            f.debug_struct("TypeLambda").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeLambda> for SyntaxNode {
    fn from(n: TypeLambda) -> Self {
        n.syntax
    }
}
impl From<TypeLambda> for SyntaxElement {
    fn from(n: TypeLambda) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeParameter {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_PARAMETER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_PARAMETER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeParameter")
                .field("name", &support::DebugSyntaxResult(self.name()))
                .field("kind", &support::DebugOptionalElement(self.kind()))
                .finish()
        } else {
            f.debug_struct("TypeParameter").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeParameter> for SyntaxNode {
    fn from(n: TypeParameter) -> Self {
        n.syntax
    }
}
impl From<TypeParameter> for SyntaxElement {
    fn from(n: TypeParameter) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeParameterKind {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_PARAMETER_KIND as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_PARAMETER_KIND
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeParameterKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeParameterKind")
                .field(
                    "colon_token",
                    &support::DebugSyntaxResult(self.colon_token()),
                )
                .field("kind", &support::DebugSyntaxResult(self.kind()))
                .finish()
        } else {
            f.debug_struct("TypeParameterKind").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeParameterKind> for SyntaxNode {
    fn from(n: TypeParameterKind) -> Self {
        n.syntax
    }
}
impl From<TypeParameterKind> for SyntaxElement {
    fn from(n: TypeParameterKind) -> Self {
        n.syntax.into()
    }
}
impl AstNode for TypeParameters {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_PARAMETERS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_PARAMETERS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for TypeParameters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("TypeParameters")
                .field(
                    "l_brack_token",
                    &support::DebugSyntaxResult(self.l_brack_token()),
                )
                .field("parameters", &self.parameters())
                .field(
                    "r_brack_token",
                    &support::DebugSyntaxResult(self.r_brack_token()),
                )
                .finish()
        } else {
            f.debug_struct("TypeParameters").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<TypeParameters> for SyntaxNode {
    fn from(n: TypeParameters) -> Self {
        n.syntax
    }
}
impl From<TypeParameters> for SyntaxElement {
    fn from(n: TypeParameters) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UfcsCall {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(UFCS_CALL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == UFCS_CALL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UfcsCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UfcsCall")
                .field("receiver", &support::DebugSyntaxResult(self.receiver()))
                .field(
                    "arrow_token",
                    &support::DebugSyntaxResult(self.arrow_token()),
                )
                .field("callee", &support::DebugSyntaxResult(self.callee()))
                .field(
                    "dictionaries",
                    &support::DebugOptionalElement(self.dictionaries()),
                )
                .field(
                    "l_paren_token",
                    &support::DebugSyntaxResult(self.l_paren_token()),
                )
                .field("arguments", &self.arguments())
                .field(
                    "r_paren_token",
                    &support::DebugSyntaxResult(self.r_paren_token()),
                )
                .finish()
        } else {
            f.debug_struct("UfcsCall").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UfcsCall> for SyntaxNode {
    fn from(n: UfcsCall) -> Self {
        n.syntax
    }
}
impl From<UfcsCall> for SyntaxElement {
    fn from(n: UfcsCall) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UnaryExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(UNARY_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == UNARY_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UnaryExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UnaryExpr")
                .field(
                    "operator_token",
                    &support::DebugSyntaxResult(self.operator_token()),
                )
                .field("operand", &support::DebugSyntaxResult(self.operand()))
                .finish()
        } else {
            f.debug_struct("UnaryExpr").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UnaryExpr> for SyntaxNode {
    fn from(n: UnaryExpr) -> Self {
        n.syntax
    }
}
impl From<UnaryExpr> for SyntaxElement {
    fn from(n: UnaryExpr) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UseAlias {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(USE_ALIAS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == USE_ALIAS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UseAlias {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UseAlias")
                .field("as_token", &support::DebugSyntaxResult(self.as_token()))
                .field("name", &support::DebugSyntaxResult(self.name()))
                .finish()
        } else {
            f.debug_struct("UseAlias").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UseAlias> for SyntaxNode {
    fn from(n: UseAlias) -> Self {
        n.syntax
    }
}
impl From<UseAlias> for SyntaxElement {
    fn from(n: UseAlias) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UseDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(USE_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == USE_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UseDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UseDecl")
                .field(
                    "visibility_token",
                    &support::DebugOptionalElement(self.visibility_token()),
                )
                .field("use_token", &support::DebugSyntaxResult(self.use_token()))
                .field("tree", &support::DebugSyntaxResult(self.tree()))
                .finish()
        } else {
            f.debug_struct("UseDecl").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UseDecl> for SyntaxNode {
    fn from(n: UseDecl) -> Self {
        n.syntax
    }
}
impl From<UseDecl> for SyntaxElement {
    fn from(n: UseDecl) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UseGroup {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(USE_GROUP as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == USE_GROUP
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UseGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UseGroup")
                .field(
                    "double_colon_token",
                    &support::DebugSyntaxResult(self.double_colon_token()),
                )
                .field(
                    "l_curly_token",
                    &support::DebugSyntaxResult(self.l_curly_token()),
                )
                .field("items", &self.items())
                .field(
                    "r_curly_token",
                    &support::DebugSyntaxResult(self.r_curly_token()),
                )
                .finish()
        } else {
            f.debug_struct("UseGroup").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UseGroup> for SyntaxNode {
    fn from(n: UseGroup) -> Self {
        n.syntax
    }
}
impl From<UseGroup> for SyntaxElement {
    fn from(n: UseGroup) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UseSelf {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(USE_SELF as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == USE_SELF
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UseSelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UseSelf")
                .field("self_token", &support::DebugSyntaxResult(self.self_token()))
                .field("alias", &support::DebugOptionalElement(self.alias()))
                .finish()
        } else {
            f.debug_struct("UseSelf").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UseSelf> for SyntaxNode {
    fn from(n: UseSelf) -> Self {
        n.syntax
    }
}
impl From<UseSelf> for SyntaxElement {
    fn from(n: UseSelf) -> Self {
        n.syntax.into()
    }
}
impl AstNode for UseTree {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(USE_TREE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == USE_TREE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for UseTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("UseTree")
                .field("path", &support::DebugSyntaxResult(self.path()))
                .field("group", &support::DebugOptionalElement(self.group()))
                .field("alias", &support::DebugOptionalElement(self.alias()))
                .finish()
        } else {
            f.debug_struct("UseTree").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<UseTree> for SyntaxNode {
    fn from(n: UseTree) -> Self {
        n.syntax
    }
}
impl From<UseTree> for SyntaxElement {
    fn from(n: UseTree) -> Self {
        n.syntax.into()
    }
}
impl AstNode for WildcardPat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(WILDCARD_PAT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == WILDCARD_PAT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for WildcardPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        thread_local! { static DEPTH : std :: cell :: Cell < u8 > = const { std :: cell :: Cell :: new (0) } };
        let current_depth = DEPTH.get();
        let result = if current_depth < 16 {
            DEPTH.set(current_depth + 1);
            f.debug_struct("WildcardPat")
                .field(
                    "underscore_token",
                    &support::DebugSyntaxResult(self.underscore_token()),
                )
                .finish()
        } else {
            f.debug_struct("WildcardPat").finish()
        };
        DEPTH.set(current_depth);
        result
    }
}
impl From<WildcardPat> for SyntaxNode {
    fn from(n: WildcardPat) -> Self {
        n.syntax
    }
}
impl From<WildcardPat> for SyntaxElement {
    fn from(n: WildcardPat) -> Self {
        n.syntax.into()
    }
}
impl From<NamedField> for AdtField {
    fn from(node: NamedField) -> Self {
        Self::NamedField(node)
    }
}
impl From<PositionalField> for AdtField {
    fn from(node: PositionalField) -> Self {
        Self::PositionalField(node)
    }
}
impl AstNode for AdtField {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = NamedField::KIND_SET.union(PositionalField::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, NAMED_FIELD | POSITIONAL_FIELD)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            NAMED_FIELD => Self::NamedField(NamedField { syntax }),
            POSITIONAL_FIELD => Self::PositionalField(PositionalField { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::NamedField(it) => it.syntax(),
            Self::PositionalField(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::NamedField(it) => it.into_syntax(),
            Self::PositionalField(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for AdtField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NamedField(it) => std::fmt::Debug::fmt(it, f),
            Self::PositionalField(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<AdtField> for SyntaxNode {
    fn from(n: AdtField) -> Self {
        match n {
            AdtField::NamedField(it) => it.into_syntax(),
            AdtField::PositionalField(it) => it.into_syntax(),
        }
    }
}
impl From<AdtField> for SyntaxElement {
    fn from(n: AdtField) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<BogusParameter> for AnyParameter {
    fn from(node: BogusParameter) -> Self {
        Self::BogusParameter(node)
    }
}
impl From<Parameter> for AnyParameter {
    fn from(node: Parameter) -> Self {
        Self::Parameter(node)
    }
}
impl AstNode for AnyParameter {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = BogusParameter::KIND_SET.union(Parameter::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, BOGUS_PARAMETER | PARAMETER)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            BOGUS_PARAMETER => Self::BogusParameter(BogusParameter { syntax }),
            PARAMETER => Self::Parameter(Parameter { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::BogusParameter(it) => it.syntax(),
            Self::Parameter(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::BogusParameter(it) => it.into_syntax(),
            Self::Parameter(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for AnyParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BogusParameter(it) => std::fmt::Debug::fmt(it, f),
            Self::Parameter(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<AnyParameter> for SyntaxNode {
    fn from(n: AnyParameter) -> Self {
        match n {
            AnyParameter::BogusParameter(it) => it.into_syntax(),
            AnyParameter::Parameter(it) => it.into_syntax(),
        }
    }
}
impl From<AnyParameter> for SyntaxElement {
    fn from(n: AnyParameter) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<ArrowParameter> for ArrowParameterList {
    fn from(node: ArrowParameter) -> Self {
        Self::ArrowParameter(node)
    }
}
impl From<TupleType> for ArrowParameterList {
    fn from(node: TupleType) -> Self {
        Self::TupleType(node)
    }
}
impl AstNode for ArrowParameterList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = ArrowParameter::KIND_SET.union(TupleType::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, ARROW_PARAMETER | TUPLE_TYPE)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            ARROW_PARAMETER => Self::ArrowParameter(ArrowParameter { syntax }),
            TUPLE_TYPE => Self::TupleType(TupleType { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::ArrowParameter(it) => it.syntax(),
            Self::TupleType(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::ArrowParameter(it) => it.into_syntax(),
            Self::TupleType(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for ArrowParameterList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ArrowParameter(it) => std::fmt::Debug::fmt(it, f),
            Self::TupleType(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<ArrowParameterList> for SyntaxNode {
    fn from(n: ArrowParameterList) -> Self {
        match n {
            ArrowParameterList::ArrowParameter(it) => it.into_syntax(),
            ArrowParameterList::TupleType(it) => it.into_syntax(),
        }
    }
}
impl From<ArrowParameterList> for SyntaxElement {
    fn from(n: ArrowParameterList) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<AssocTypeDecl> for ClassMember {
    fn from(node: AssocTypeDecl) -> Self {
        Self::AssocTypeDecl(node)
    }
}
impl From<BogusClassMember> for ClassMember {
    fn from(node: BogusClassMember) -> Self {
        Self::BogusClassMember(node)
    }
}
impl From<FunDecl> for ClassMember {
    fn from(node: FunDecl) -> Self {
        Self::FunDecl(node)
    }
}
impl From<RequiredDecl> for ClassMember {
    fn from(node: RequiredDecl) -> Self {
        Self::RequiredDecl(node)
    }
}
impl AstNode for ClassMember {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = AssocTypeDecl::KIND_SET
        .union(BogusClassMember::KIND_SET)
        .union(FunDecl::KIND_SET)
        .union(RequiredDecl::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            ASSOC_TYPE_DECL | BOGUS_CLASS_MEMBER | FUN_DECL | REQUIRED_DECL
        )
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            ASSOC_TYPE_DECL => Self::AssocTypeDecl(AssocTypeDecl { syntax }),
            BOGUS_CLASS_MEMBER => Self::BogusClassMember(BogusClassMember { syntax }),
            FUN_DECL => Self::FunDecl(FunDecl { syntax }),
            REQUIRED_DECL => Self::RequiredDecl(RequiredDecl { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::AssocTypeDecl(it) => it.syntax(),
            Self::BogusClassMember(it) => it.syntax(),
            Self::FunDecl(it) => it.syntax(),
            Self::RequiredDecl(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::AssocTypeDecl(it) => it.into_syntax(),
            Self::BogusClassMember(it) => it.into_syntax(),
            Self::FunDecl(it) => it.into_syntax(),
            Self::RequiredDecl(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for ClassMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AssocTypeDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::BogusClassMember(it) => std::fmt::Debug::fmt(it, f),
            Self::FunDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::RequiredDecl(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<ClassMember> for SyntaxNode {
    fn from(n: ClassMember) -> Self {
        match n {
            ClassMember::AssocTypeDecl(it) => it.into_syntax(),
            ClassMember::BogusClassMember(it) => it.into_syntax(),
            ClassMember::FunDecl(it) => it.into_syntax(),
            ClassMember::RequiredDecl(it) => it.into_syntax(),
        }
    }
}
impl From<ClassMember> for SyntaxElement {
    fn from(n: ClassMember) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<ConstraintBinder> for Constraint {
    fn from(node: ConstraintBinder) -> Self {
        Self::ConstraintBinder(node)
    }
}
impl From<ConstraintEquation> for Constraint {
    fn from(node: ConstraintEquation) -> Self {
        Self::ConstraintEquation(node)
    }
}
impl AstNode for Constraint {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        ConstraintBinder::KIND_SET.union(ConstraintEquation::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, CONSTRAINT_BINDER | CONSTRAINT_EQUATION)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            CONSTRAINT_BINDER => Self::ConstraintBinder(ConstraintBinder { syntax }),
            CONSTRAINT_EQUATION => Self::ConstraintEquation(ConstraintEquation { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::ConstraintBinder(it) => it.syntax(),
            Self::ConstraintEquation(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::ConstraintBinder(it) => it.into_syntax(),
            Self::ConstraintEquation(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for Constraint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ConstraintBinder(it) => std::fmt::Debug::fmt(it, f),
            Self::ConstraintEquation(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<Constraint> for SyntaxNode {
    fn from(n: Constraint) -> Self {
        match n {
            Constraint::ConstraintBinder(it) => it.into_syntax(),
            Constraint::ConstraintEquation(it) => it.into_syntax(),
        }
    }
}
impl From<Constraint> for SyntaxElement {
    fn from(n: Constraint) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<DictionaryEntryNamed> for DictionaryEntry {
    fn from(node: DictionaryEntryNamed) -> Self {
        Self::DictionaryEntryNamed(node)
    }
}
impl From<Entry> for DictionaryEntry {
    fn from(node: Entry) -> Self {
        Self::Entry(node)
    }
}
impl AstNode for DictionaryEntry {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = DictionaryEntryNamed::KIND_SET.union(Entry::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, DICTIONARY_ENTRY_NAMED | ENTRY)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            DICTIONARY_ENTRY_NAMED => Self::DictionaryEntryNamed(DictionaryEntryNamed { syntax }),
            ENTRY => Self::Entry(Entry { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::DictionaryEntryNamed(it) => it.syntax(),
            Self::Entry(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::DictionaryEntryNamed(it) => it.into_syntax(),
            Self::Entry(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for DictionaryEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DictionaryEntryNamed(it) => std::fmt::Debug::fmt(it, f),
            Self::Entry(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<DictionaryEntry> for SyntaxNode {
    fn from(n: DictionaryEntry) -> Self {
        match n {
            DictionaryEntry::DictionaryEntryNamed(it) => it.into_syntax(),
            DictionaryEntry::Entry(it) => it.into_syntax(),
        }
    }
}
impl From<DictionaryEntry> for SyntaxElement {
    fn from(n: DictionaryEntry) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<BinExpr> for Expr {
    fn from(node: BinExpr) -> Self {
        Self::BinExpr(node)
    }
}
impl From<BogusExpr> for Expr {
    fn from(node: BogusExpr) -> Self {
        Self::BogusExpr(node)
    }
}
impl From<CallExpr> for Expr {
    fn from(node: CallExpr) -> Self {
        Self::CallExpr(node)
    }
}
impl From<FieldExpr> for Expr {
    fn from(node: FieldExpr) -> Self {
        Self::FieldExpr(node)
    }
}
impl From<IfExpr> for Expr {
    fn from(node: IfExpr) -> Self {
        Self::IfExpr(node)
    }
}
impl From<LambdaExpr> for Expr {
    fn from(node: LambdaExpr) -> Self {
        Self::LambdaExpr(node)
    }
}
impl From<LetExpr> for Expr {
    fn from(node: LetExpr) -> Self {
        Self::LetExpr(node)
    }
}
impl From<LocalExpr> for Expr {
    fn from(node: LocalExpr) -> Self {
        Self::LocalExpr(node)
    }
}
impl From<MatchExpr> for Expr {
    fn from(node: MatchExpr) -> Self {
        Self::MatchExpr(node)
    }
}
impl From<ParenExpr> for Expr {
    fn from(node: ParenExpr) -> Self {
        Self::ParenExpr(node)
    }
}
impl From<PathExpr> for Expr {
    fn from(node: PathExpr) -> Self {
        Self::PathExpr(node)
    }
}
impl From<PipeExpr> for Expr {
    fn from(node: PipeExpr) -> Self {
        Self::PipeExpr(node)
    }
}
impl From<PlaceholderExpr> for Expr {
    fn from(node: PlaceholderExpr) -> Self {
        Self::PlaceholderExpr(node)
    }
}
impl From<UfcsCall> for Expr {
    fn from(node: UfcsCall) -> Self {
        Self::UfcsCall(node)
    }
}
impl From<UnaryExpr> for Expr {
    fn from(node: UnaryExpr) -> Self {
        Self::UnaryExpr(node)
    }
}
impl AstNode for Expr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = BinExpr::KIND_SET
        .union(BogusExpr::KIND_SET)
        .union(CallExpr::KIND_SET)
        .union(FieldExpr::KIND_SET)
        .union(IfExpr::KIND_SET)
        .union(LambdaExpr::KIND_SET)
        .union(LetExpr::KIND_SET)
        .union(Literal::KIND_SET)
        .union(LocalExpr::KIND_SET)
        .union(MatchExpr::KIND_SET)
        .union(ParenExpr::KIND_SET)
        .union(PathExpr::KIND_SET)
        .union(PipeExpr::KIND_SET)
        .union(PlaceholderExpr::KIND_SET)
        .union(UfcsCall::KIND_SET)
        .union(UnaryExpr::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        match kind {
            BIN_EXPR | BOGUS_EXPR | CALL_EXPR | FIELD_EXPR | IF_EXPR | LAMBDA_EXPR | LET_EXPR
            | LOCAL_EXPR | MATCH_EXPR | PAREN_EXPR | PATH_EXPR | PIPE_EXPR | PLACEHOLDER_EXPR
            | UFCS_CALL | UNARY_EXPR => true,
            k if Literal::can_cast(k) => true,
            _ => false,
        }
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            BIN_EXPR => Self::BinExpr(BinExpr { syntax }),
            BOGUS_EXPR => Self::BogusExpr(BogusExpr { syntax }),
            CALL_EXPR => Self::CallExpr(CallExpr { syntax }),
            FIELD_EXPR => Self::FieldExpr(FieldExpr { syntax }),
            IF_EXPR => Self::IfExpr(IfExpr { syntax }),
            LAMBDA_EXPR => Self::LambdaExpr(LambdaExpr { syntax }),
            LET_EXPR => Self::LetExpr(LetExpr { syntax }),
            LOCAL_EXPR => Self::LocalExpr(LocalExpr { syntax }),
            MATCH_EXPR => Self::MatchExpr(MatchExpr { syntax }),
            PAREN_EXPR => Self::ParenExpr(ParenExpr { syntax }),
            PATH_EXPR => Self::PathExpr(PathExpr { syntax }),
            PIPE_EXPR => Self::PipeExpr(PipeExpr { syntax }),
            PLACEHOLDER_EXPR => Self::PlaceholderExpr(PlaceholderExpr { syntax }),
            UFCS_CALL => Self::UfcsCall(UfcsCall { syntax }),
            UNARY_EXPR => Self::UnaryExpr(UnaryExpr { syntax }),
            _ => {
                if let Some(literal) = Literal::cast(syntax) {
                    return Some(Self::Literal(literal));
                }
                return None;
            },
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::BinExpr(it) => it.syntax(),
            Self::BogusExpr(it) => it.syntax(),
            Self::CallExpr(it) => it.syntax(),
            Self::FieldExpr(it) => it.syntax(),
            Self::IfExpr(it) => it.syntax(),
            Self::LambdaExpr(it) => it.syntax(),
            Self::LetExpr(it) => it.syntax(),
            Self::LocalExpr(it) => it.syntax(),
            Self::MatchExpr(it) => it.syntax(),
            Self::ParenExpr(it) => it.syntax(),
            Self::PathExpr(it) => it.syntax(),
            Self::PipeExpr(it) => it.syntax(),
            Self::PlaceholderExpr(it) => it.syntax(),
            Self::UfcsCall(it) => it.syntax(),
            Self::UnaryExpr(it) => it.syntax(),
            Self::Literal(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::BinExpr(it) => it.into_syntax(),
            Self::BogusExpr(it) => it.into_syntax(),
            Self::CallExpr(it) => it.into_syntax(),
            Self::FieldExpr(it) => it.into_syntax(),
            Self::IfExpr(it) => it.into_syntax(),
            Self::LambdaExpr(it) => it.into_syntax(),
            Self::LetExpr(it) => it.into_syntax(),
            Self::LocalExpr(it) => it.into_syntax(),
            Self::MatchExpr(it) => it.into_syntax(),
            Self::ParenExpr(it) => it.into_syntax(),
            Self::PathExpr(it) => it.into_syntax(),
            Self::PipeExpr(it) => it.into_syntax(),
            Self::PlaceholderExpr(it) => it.into_syntax(),
            Self::UfcsCall(it) => it.into_syntax(),
            Self::UnaryExpr(it) => it.into_syntax(),
            Self::Literal(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BinExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::BogusExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::CallExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::FieldExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::IfExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::LambdaExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::LetExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::Literal(it) => std::fmt::Debug::fmt(it, f),
            Self::LocalExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::MatchExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::ParenExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::PathExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::PipeExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::PlaceholderExpr(it) => std::fmt::Debug::fmt(it, f),
            Self::UfcsCall(it) => std::fmt::Debug::fmt(it, f),
            Self::UnaryExpr(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<Expr> for SyntaxNode {
    fn from(n: Expr) -> Self {
        match n {
            Expr::BinExpr(it) => it.into_syntax(),
            Expr::BogusExpr(it) => it.into_syntax(),
            Expr::CallExpr(it) => it.into_syntax(),
            Expr::FieldExpr(it) => it.into_syntax(),
            Expr::IfExpr(it) => it.into_syntax(),
            Expr::LambdaExpr(it) => it.into_syntax(),
            Expr::LetExpr(it) => it.into_syntax(),
            Expr::Literal(it) => it.into_syntax(),
            Expr::LocalExpr(it) => it.into_syntax(),
            Expr::MatchExpr(it) => it.into_syntax(),
            Expr::ParenExpr(it) => it.into_syntax(),
            Expr::PathExpr(it) => it.into_syntax(),
            Expr::PipeExpr(it) => it.into_syntax(),
            Expr::PlaceholderExpr(it) => it.into_syntax(),
            Expr::UfcsCall(it) => it.into_syntax(),
            Expr::UnaryExpr(it) => it.into_syntax(),
        }
    }
}
impl From<Expr> for SyntaxElement {
    fn from(n: Expr) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<ImplEntry> for ImplBody {
    fn from(node: ImplEntry) -> Self {
        Self::ImplEntry(node)
    }
}
impl From<ImplMembers> for ImplBody {
    fn from(node: ImplMembers) -> Self {
        Self::ImplMembers(node)
    }
}
impl AstNode for ImplBody {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = ImplEntry::KIND_SET.union(ImplMembers::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, IMPL_ENTRY | IMPL_MEMBERS)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            IMPL_ENTRY => Self::ImplEntry(ImplEntry { syntax }),
            IMPL_MEMBERS => Self::ImplMembers(ImplMembers { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::ImplEntry(it) => it.syntax(),
            Self::ImplMembers(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::ImplEntry(it) => it.into_syntax(),
            Self::ImplMembers(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for ImplBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ImplEntry(it) => std::fmt::Debug::fmt(it, f),
            Self::ImplMembers(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<ImplBody> for SyntaxNode {
    fn from(n: ImplBody) -> Self {
        match n {
            ImplBody::ImplEntry(it) => it.into_syntax(),
            ImplBody::ImplMembers(it) => it.into_syntax(),
        }
    }
}
impl From<ImplBody> for SyntaxElement {
    fn from(n: ImplBody) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<AssocTypeDecl> for ImplMember {
    fn from(node: AssocTypeDecl) -> Self {
        Self::AssocTypeDecl(node)
    }
}
impl From<BogusImplMember> for ImplMember {
    fn from(node: BogusImplMember) -> Self {
        Self::BogusImplMember(node)
    }
}
impl From<FunDecl> for ImplMember {
    fn from(node: FunDecl) -> Self {
        Self::FunDecl(node)
    }
}
impl AstNode for ImplMember {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = AssocTypeDecl::KIND_SET
        .union(BogusImplMember::KIND_SET)
        .union(FunDecl::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, ASSOC_TYPE_DECL | BOGUS_IMPL_MEMBER | FUN_DECL)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            ASSOC_TYPE_DECL => Self::AssocTypeDecl(AssocTypeDecl { syntax }),
            BOGUS_IMPL_MEMBER => Self::BogusImplMember(BogusImplMember { syntax }),
            FUN_DECL => Self::FunDecl(FunDecl { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::AssocTypeDecl(it) => it.syntax(),
            Self::BogusImplMember(it) => it.syntax(),
            Self::FunDecl(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::AssocTypeDecl(it) => it.into_syntax(),
            Self::BogusImplMember(it) => it.into_syntax(),
            Self::FunDecl(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for ImplMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AssocTypeDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::BogusImplMember(it) => std::fmt::Debug::fmt(it, f),
            Self::FunDecl(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<ImplMember> for SyntaxNode {
    fn from(n: ImplMember) -> Self {
        match n {
            ImplMember::AssocTypeDecl(it) => it.into_syntax(),
            ImplMember::BogusImplMember(it) => it.into_syntax(),
            ImplMember::FunDecl(it) => it.into_syntax(),
        }
    }
}
impl From<ImplMember> for SyntaxElement {
    fn from(n: ImplMember) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<BoolLiteral> for Literal {
    fn from(node: BoolLiteral) -> Self {
        Self::BoolLiteral(node)
    }
}
impl From<IntLiteral> for Literal {
    fn from(node: IntLiteral) -> Self {
        Self::IntLiteral(node)
    }
}
impl From<StringLiteral> for Literal {
    fn from(node: StringLiteral) -> Self {
        Self::StringLiteral(node)
    }
}
impl AstNode for Literal {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = BoolLiteral::KIND_SET
        .union(IntLiteral::KIND_SET)
        .union(StringLiteral::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, BOOL_LITERAL | INT_LITERAL | STRING_LITERAL)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            BOOL_LITERAL => Self::BoolLiteral(BoolLiteral { syntax }),
            INT_LITERAL => Self::IntLiteral(IntLiteral { syntax }),
            STRING_LITERAL => Self::StringLiteral(StringLiteral { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::BoolLiteral(it) => it.syntax(),
            Self::IntLiteral(it) => it.syntax(),
            Self::StringLiteral(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::BoolLiteral(it) => it.into_syntax(),
            Self::IntLiteral(it) => it.into_syntax(),
            Self::StringLiteral(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for Literal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BoolLiteral(it) => std::fmt::Debug::fmt(it, f),
            Self::IntLiteral(it) => std::fmt::Debug::fmt(it, f),
            Self::StringLiteral(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<Literal> for SyntaxNode {
    fn from(n: Literal) -> Self {
        match n {
            Literal::BoolLiteral(it) => it.into_syntax(),
            Literal::IntLiteral(it) => it.into_syntax(),
            Literal::StringLiteral(it) => it.into_syntax(),
        }
    }
}
impl From<Literal> for SyntaxElement {
    fn from(n: Literal) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<AdtDecl> for ModuleItem {
    fn from(node: AdtDecl) -> Self {
        Self::AdtDecl(node)
    }
}
impl From<BogusDecl> for ModuleItem {
    fn from(node: BogusDecl) -> Self {
        Self::BogusDecl(node)
    }
}
impl From<ClassDecl> for ModuleItem {
    fn from(node: ClassDecl) -> Self {
        Self::ClassDecl(node)
    }
}
impl From<FunDecl> for ModuleItem {
    fn from(node: FunDecl) -> Self {
        Self::FunDecl(node)
    }
}
impl From<ImplDecl> for ModuleItem {
    fn from(node: ImplDecl) -> Self {
        Self::ImplDecl(node)
    }
}
impl From<TypeAliasDecl> for ModuleItem {
    fn from(node: TypeAliasDecl) -> Self {
        Self::TypeAliasDecl(node)
    }
}
impl From<UseDecl> for ModuleItem {
    fn from(node: UseDecl) -> Self {
        Self::UseDecl(node)
    }
}
impl AstNode for ModuleItem {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = AdtDecl::KIND_SET
        .union(BogusDecl::KIND_SET)
        .union(ClassDecl::KIND_SET)
        .union(FunDecl::KIND_SET)
        .union(ImplDecl::KIND_SET)
        .union(TypeAliasDecl::KIND_SET)
        .union(UseDecl::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            ADT_DECL | BOGUS_DECL | CLASS_DECL | FUN_DECL | IMPL_DECL | TYPE_ALIAS_DECL | USE_DECL
        )
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            ADT_DECL => Self::AdtDecl(AdtDecl { syntax }),
            BOGUS_DECL => Self::BogusDecl(BogusDecl { syntax }),
            CLASS_DECL => Self::ClassDecl(ClassDecl { syntax }),
            FUN_DECL => Self::FunDecl(FunDecl { syntax }),
            IMPL_DECL => Self::ImplDecl(ImplDecl { syntax }),
            TYPE_ALIAS_DECL => Self::TypeAliasDecl(TypeAliasDecl { syntax }),
            USE_DECL => Self::UseDecl(UseDecl { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::AdtDecl(it) => it.syntax(),
            Self::BogusDecl(it) => it.syntax(),
            Self::ClassDecl(it) => it.syntax(),
            Self::FunDecl(it) => it.syntax(),
            Self::ImplDecl(it) => it.syntax(),
            Self::TypeAliasDecl(it) => it.syntax(),
            Self::UseDecl(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::AdtDecl(it) => it.into_syntax(),
            Self::BogusDecl(it) => it.into_syntax(),
            Self::ClassDecl(it) => it.into_syntax(),
            Self::FunDecl(it) => it.into_syntax(),
            Self::ImplDecl(it) => it.into_syntax(),
            Self::TypeAliasDecl(it) => it.into_syntax(),
            Self::UseDecl(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for ModuleItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AdtDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::BogusDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::ClassDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::FunDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::ImplDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::TypeAliasDecl(it) => std::fmt::Debug::fmt(it, f),
            Self::UseDecl(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<ModuleItem> for SyntaxNode {
    fn from(n: ModuleItem) -> Self {
        match n {
            ModuleItem::AdtDecl(it) => it.into_syntax(),
            ModuleItem::BogusDecl(it) => it.into_syntax(),
            ModuleItem::ClassDecl(it) => it.into_syntax(),
            ModuleItem::FunDecl(it) => it.into_syntax(),
            ModuleItem::ImplDecl(it) => it.into_syntax(),
            ModuleItem::TypeAliasDecl(it) => it.into_syntax(),
            ModuleItem::UseDecl(it) => it.into_syntax(),
        }
    }
}
impl From<ModuleItem> for SyntaxElement {
    fn from(n: ModuleItem) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<BogusPat> for Pat {
    fn from(node: BogusPat) -> Self {
        Self::BogusPat(node)
    }
}
impl From<ConstructorPat> for Pat {
    fn from(node: ConstructorPat) -> Self {
        Self::ConstructorPat(node)
    }
}
impl From<LiteralPat> for Pat {
    fn from(node: LiteralPat) -> Self {
        Self::LiteralPat(node)
    }
}
impl From<ParenPat> for Pat {
    fn from(node: ParenPat) -> Self {
        Self::ParenPat(node)
    }
}
impl From<PathPat> for Pat {
    fn from(node: PathPat) -> Self {
        Self::PathPat(node)
    }
}
impl From<WildcardPat> for Pat {
    fn from(node: WildcardPat) -> Self {
        Self::WildcardPat(node)
    }
}
impl AstNode for Pat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = BogusPat::KIND_SET
        .union(ConstructorPat::KIND_SET)
        .union(LiteralPat::KIND_SET)
        .union(ParenPat::KIND_SET)
        .union(PathPat::KIND_SET)
        .union(WildcardPat::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            BOGUS_PAT | CONSTRUCTOR_PAT | LITERAL_PAT | PAREN_PAT | PATH_PAT | WILDCARD_PAT
        )
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            BOGUS_PAT => Self::BogusPat(BogusPat { syntax }),
            CONSTRUCTOR_PAT => Self::ConstructorPat(ConstructorPat { syntax }),
            LITERAL_PAT => Self::LiteralPat(LiteralPat { syntax }),
            PAREN_PAT => Self::ParenPat(ParenPat { syntax }),
            PATH_PAT => Self::PathPat(PathPat { syntax }),
            WILDCARD_PAT => Self::WildcardPat(WildcardPat { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::BogusPat(it) => it.syntax(),
            Self::ConstructorPat(it) => it.syntax(),
            Self::LiteralPat(it) => it.syntax(),
            Self::ParenPat(it) => it.syntax(),
            Self::PathPat(it) => it.syntax(),
            Self::WildcardPat(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::BogusPat(it) => it.into_syntax(),
            Self::ConstructorPat(it) => it.into_syntax(),
            Self::LiteralPat(it) => it.into_syntax(),
            Self::ParenPat(it) => it.into_syntax(),
            Self::PathPat(it) => it.into_syntax(),
            Self::WildcardPat(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for Pat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BogusPat(it) => std::fmt::Debug::fmt(it, f),
            Self::ConstructorPat(it) => std::fmt::Debug::fmt(it, f),
            Self::LiteralPat(it) => std::fmt::Debug::fmt(it, f),
            Self::ParenPat(it) => std::fmt::Debug::fmt(it, f),
            Self::PathPat(it) => std::fmt::Debug::fmt(it, f),
            Self::WildcardPat(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<Pat> for SyntaxNode {
    fn from(n: Pat) -> Self {
        match n {
            Pat::BogusPat(it) => it.into_syntax(),
            Pat::ConstructorPat(it) => it.into_syntax(),
            Pat::LiteralPat(it) => it.into_syntax(),
            Pat::ParenPat(it) => it.into_syntax(),
            Pat::PathPat(it) => it.into_syntax(),
            Pat::WildcardPat(it) => it.into_syntax(),
        }
    }
}
impl From<Pat> for SyntaxElement {
    fn from(n: Pat) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<Name> for PathRoot {
    fn from(node: Name) -> Self {
        Self::Name(node)
    }
}
impl From<Project> for PathRoot {
    fn from(node: Project) -> Self {
        Self::Project(node)
    }
}
impl AstNode for PathRoot {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = Name::KIND_SET.union(Project::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, NAME | PROJECT)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            NAME => Self::Name(Name { syntax }),
            PROJECT => Self::Project(Project { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::Name(it) => it.syntax(),
            Self::Project(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::Name(it) => it.into_syntax(),
            Self::Project(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for PathRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(it) => std::fmt::Debug::fmt(it, f),
            Self::Project(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<PathRoot> for SyntaxNode {
    fn from(n: PathRoot) -> Self {
        match n {
            PathRoot::Name(it) => it.into_syntax(),
            PathRoot::Project(it) => it.into_syntax(),
        }
    }
}
impl From<PathRoot> for SyntaxElement {
    fn from(n: PathRoot) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<NamedPatternArgument> for PatternArgument {
    fn from(node: NamedPatternArgument) -> Self {
        Self::NamedPatternArgument(node)
    }
}
impl AstNode for PatternArgument {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = NamedPatternArgument::KIND_SET.union(Pat::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        match kind {
            NAMED_PATTERN_ARGUMENT => true,
            k if Pat::can_cast(k) => true,
            _ => false,
        }
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            NAMED_PATTERN_ARGUMENT => Self::NamedPatternArgument(NamedPatternArgument { syntax }),
            _ => {
                if let Some(pat) = Pat::cast(syntax) {
                    return Some(Self::Pat(pat));
                }
                return None;
            },
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::NamedPatternArgument(it) => it.syntax(),
            Self::Pat(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::NamedPatternArgument(it) => it.into_syntax(),
            Self::Pat(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for PatternArgument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NamedPatternArgument(it) => std::fmt::Debug::fmt(it, f),
            Self::Pat(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<PatternArgument> for SyntaxNode {
    fn from(n: PatternArgument) -> Self {
        match n {
            PatternArgument::NamedPatternArgument(it) => it.into_syntax(),
            PatternArgument::Pat(it) => it.into_syntax(),
        }
    }
}
impl From<PatternArgument> for SyntaxElement {
    fn from(n: PatternArgument) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<RequiredConjunction> for RequiredFormula {
    fn from(node: RequiredConjunction) -> Self {
        Self::RequiredConjunction(node)
    }
}
impl From<RequiredDisjunction> for RequiredFormula {
    fn from(node: RequiredDisjunction) -> Self {
        Self::RequiredDisjunction(node)
    }
}
impl From<RequiredGroup> for RequiredFormula {
    fn from(node: RequiredGroup) -> Self {
        Self::RequiredGroup(node)
    }
}
impl From<RequiredName> for RequiredFormula {
    fn from(node: RequiredName) -> Self {
        Self::RequiredName(node)
    }
}
impl AstNode for RequiredFormula {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = RequiredConjunction::KIND_SET
        .union(RequiredDisjunction::KIND_SET)
        .union(RequiredGroup::KIND_SET)
        .union(RequiredName::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            REQUIRED_CONJUNCTION | REQUIRED_DISJUNCTION | REQUIRED_GROUP | REQUIRED_NAME
        )
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            REQUIRED_CONJUNCTION => Self::RequiredConjunction(RequiredConjunction { syntax }),
            REQUIRED_DISJUNCTION => Self::RequiredDisjunction(RequiredDisjunction { syntax }),
            REQUIRED_GROUP => Self::RequiredGroup(RequiredGroup { syntax }),
            REQUIRED_NAME => Self::RequiredName(RequiredName { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::RequiredConjunction(it) => it.syntax(),
            Self::RequiredDisjunction(it) => it.syntax(),
            Self::RequiredGroup(it) => it.syntax(),
            Self::RequiredName(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::RequiredConjunction(it) => it.into_syntax(),
            Self::RequiredDisjunction(it) => it.into_syntax(),
            Self::RequiredGroup(it) => it.into_syntax(),
            Self::RequiredName(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for RequiredFormula {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequiredConjunction(it) => std::fmt::Debug::fmt(it, f),
            Self::RequiredDisjunction(it) => std::fmt::Debug::fmt(it, f),
            Self::RequiredGroup(it) => std::fmt::Debug::fmt(it, f),
            Self::RequiredName(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<RequiredFormula> for SyntaxNode {
    fn from(n: RequiredFormula) -> Self {
        match n {
            RequiredFormula::RequiredConjunction(it) => it.into_syntax(),
            RequiredFormula::RequiredDisjunction(it) => it.into_syntax(),
            RequiredFormula::RequiredGroup(it) => it.into_syntax(),
            RequiredFormula::RequiredName(it) => it.into_syntax(),
        }
    }
}
impl From<RequiredFormula> for SyntaxElement {
    fn from(n: RequiredFormula) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<ArrowType> for Type {
    fn from(node: ArrowType) -> Self {
        Self::ArrowType(node)
    }
}
impl From<BogusType> for Type {
    fn from(node: BogusType) -> Self {
        Self::BogusType(node)
    }
}
impl From<ImplType> for Type {
    fn from(node: ImplType) -> Self {
        Self::ImplType(node)
    }
}
impl From<InferType> for Type {
    fn from(node: InferType) -> Self {
        Self::InferType(node)
    }
}
impl From<ParenType> for Type {
    fn from(node: ParenType) -> Self {
        Self::ParenType(node)
    }
}
impl From<PathType> for Type {
    fn from(node: PathType) -> Self {
        Self::PathType(node)
    }
}
impl From<TypeLambda> for Type {
    fn from(node: TypeLambda) -> Self {
        Self::TypeLambda(node)
    }
}
impl AstNode for Type {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = ArrowType::KIND_SET
        .union(BogusType::KIND_SET)
        .union(ImplType::KIND_SET)
        .union(InferType::KIND_SET)
        .union(ParenType::KIND_SET)
        .union(PathType::KIND_SET)
        .union(TypeLambda::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            ARROW_TYPE | BOGUS_TYPE | IMPL_TYPE | INFER_TYPE | PAREN_TYPE | PATH_TYPE | TYPE_LAMBDA
        )
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            ARROW_TYPE => Self::ArrowType(ArrowType { syntax }),
            BOGUS_TYPE => Self::BogusType(BogusType { syntax }),
            IMPL_TYPE => Self::ImplType(ImplType { syntax }),
            INFER_TYPE => Self::InferType(InferType { syntax }),
            PAREN_TYPE => Self::ParenType(ParenType { syntax }),
            PATH_TYPE => Self::PathType(PathType { syntax }),
            TYPE_LAMBDA => Self::TypeLambda(TypeLambda { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::ArrowType(it) => it.syntax(),
            Self::BogusType(it) => it.syntax(),
            Self::ImplType(it) => it.syntax(),
            Self::InferType(it) => it.syntax(),
            Self::ParenType(it) => it.syntax(),
            Self::PathType(it) => it.syntax(),
            Self::TypeLambda(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::ArrowType(it) => it.into_syntax(),
            Self::BogusType(it) => it.into_syntax(),
            Self::ImplType(it) => it.into_syntax(),
            Self::InferType(it) => it.into_syntax(),
            Self::ParenType(it) => it.into_syntax(),
            Self::PathType(it) => it.into_syntax(),
            Self::TypeLambda(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ArrowType(it) => std::fmt::Debug::fmt(it, f),
            Self::BogusType(it) => std::fmt::Debug::fmt(it, f),
            Self::ImplType(it) => std::fmt::Debug::fmt(it, f),
            Self::InferType(it) => std::fmt::Debug::fmt(it, f),
            Self::ParenType(it) => std::fmt::Debug::fmt(it, f),
            Self::PathType(it) => std::fmt::Debug::fmt(it, f),
            Self::TypeLambda(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<Type> for SyntaxNode {
    fn from(n: Type) -> Self {
        match n {
            Type::ArrowType(it) => it.into_syntax(),
            Type::BogusType(it) => it.into_syntax(),
            Type::ImplType(it) => it.into_syntax(),
            Type::InferType(it) => it.into_syntax(),
            Type::ParenType(it) => it.into_syntax(),
            Type::PathType(it) => it.into_syntax(),
            Type::TypeLambda(it) => it.into_syntax(),
        }
    }
}
impl From<Type> for SyntaxElement {
    fn from(n: Type) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl From<BogusUseGroupItem> for UseGroupItem {
    fn from(node: BogusUseGroupItem) -> Self {
        Self::BogusUseGroupItem(node)
    }
}
impl From<UseSelf> for UseGroupItem {
    fn from(node: UseSelf) -> Self {
        Self::UseSelf(node)
    }
}
impl From<UseTree> for UseGroupItem {
    fn from(node: UseTree) -> Self {
        Self::UseTree(node)
    }
}
impl AstNode for UseGroupItem {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = BogusUseGroupItem::KIND_SET
        .union(UseSelf::KIND_SET)
        .union(UseTree::KIND_SET);
    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, BOGUS_USE_GROUP_ITEM | USE_SELF | USE_TREE)
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        let res = match syntax.kind() {
            BOGUS_USE_GROUP_ITEM => Self::BogusUseGroupItem(BogusUseGroupItem { syntax }),
            USE_SELF => Self::UseSelf(UseSelf { syntax }),
            USE_TREE => Self::UseTree(UseTree { syntax }),
            _ => return None,
        };
        Some(res)
    }
    fn syntax(&self) -> &SyntaxNode {
        match self {
            Self::BogusUseGroupItem(it) => it.syntax(),
            Self::UseSelf(it) => it.syntax(),
            Self::UseTree(it) => it.syntax(),
        }
    }
    fn into_syntax(self) -> SyntaxNode {
        match self {
            Self::BogusUseGroupItem(it) => it.into_syntax(),
            Self::UseSelf(it) => it.into_syntax(),
            Self::UseTree(it) => it.into_syntax(),
        }
    }
}
impl std::fmt::Debug for UseGroupItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BogusUseGroupItem(it) => std::fmt::Debug::fmt(it, f),
            Self::UseSelf(it) => std::fmt::Debug::fmt(it, f),
            Self::UseTree(it) => std::fmt::Debug::fmt(it, f),
        }
    }
}
impl From<UseGroupItem> for SyntaxNode {
    fn from(n: UseGroupItem) -> Self {
        match n {
            UseGroupItem::BogusUseGroupItem(it) => it.into_syntax(),
            UseGroupItem::UseSelf(it) => it.into_syntax(),
            UseGroupItem::UseTree(it) => it.into_syntax(),
        }
    }
}
impl From<UseGroupItem> for SyntaxElement {
    fn from(n: UseGroupItem) -> Self {
        let node: SyntaxNode = n.into();
        node.into()
    }
}
impl std::fmt::Display for AdtField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for AnyParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ArrowParameterList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ClassMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Constraint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for DictionaryEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ImplBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ImplMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Literal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ModuleItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Pat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PathRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PatternArgument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for RequiredFormula {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UseGroupItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for AdtConstructors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for AdtDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for AdtFields {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ArrowParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ArrowType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for AssocTypeDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for AssocTypeEquation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Attribute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for BinExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for BoolLiteral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for CallExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ClassDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ConstraintBinder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ConstraintEquation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ConstraintList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Constructor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ConstructorPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for DeriveEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for DerivingClause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for DictionaryEntryNamed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for DictionaryList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ElseBranch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for FieldExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for FunBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for FunDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for FunReturnTypeAnnotation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for IfArm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for IfExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ImplDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ImplEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ImplMembers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ImplType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for InferType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for IntLiteral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for LambdaExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for LetExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for LiteralPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for LocalExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for MatchArm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for MatchExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ModulePreamble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ModuleRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for NamedField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for NamedPatternArgument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Parameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Parameters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ParenExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ParenPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for ParenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Path {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PathExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PathPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PathQualifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PathSegment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PathType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PipeExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PlaceholderExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for PositionalField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for RequiredConjunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for RequiredDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for RequiredDisjunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for RequiredGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for RequiredName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for StringLiteral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for SuperclassList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TupleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeAliasDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeAnnotation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeLambda {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeParameterKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for TypeParameters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UfcsCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UnaryExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UseAlias {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UseDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UseGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UseSelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for UseTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
impl std::fmt::Display for WildcardPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.syntax(), f)
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Bogus {
    syntax: SyntaxNode,
}
impl Serialize for Bogus {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "Bogus")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl Bogus {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for Bogus {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> = SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for Bogus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bogus")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<Bogus> for SyntaxNode {
    fn from(n: Bogus) -> Self {
        n.syntax
    }
}
impl From<Bogus> for SyntaxElement {
    fn from(n: Bogus) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusClassMember {
    syntax: SyntaxNode,
}
impl Serialize for BogusClassMember {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusClassMember")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusClassMember {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusClassMember {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_CLASS_MEMBER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_CLASS_MEMBER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusClassMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusClassMember")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusClassMember> for SyntaxNode {
    fn from(n: BogusClassMember) -> Self {
        n.syntax
    }
}
impl From<BogusClassMember> for SyntaxElement {
    fn from(n: BogusClassMember) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusDecl {
    syntax: SyntaxNode,
}
impl Serialize for BogusDecl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusDecl")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusDecl {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusDecl {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_DECL as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_DECL
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusDecl")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusDecl> for SyntaxNode {
    fn from(n: BogusDecl) -> Self {
        n.syntax
    }
}
impl From<BogusDecl> for SyntaxElement {
    fn from(n: BogusDecl) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusExpr {
    syntax: SyntaxNode,
}
impl Serialize for BogusExpr {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusExpr")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusExpr {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusExpr {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_EXPR as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_EXPR
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusExpr")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusExpr> for SyntaxNode {
    fn from(n: BogusExpr) -> Self {
        n.syntax
    }
}
impl From<BogusExpr> for SyntaxElement {
    fn from(n: BogusExpr) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusImplMember {
    syntax: SyntaxNode,
}
impl Serialize for BogusImplMember {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusImplMember")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusImplMember {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusImplMember {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_IMPL_MEMBER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_IMPL_MEMBER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusImplMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusImplMember")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusImplMember> for SyntaxNode {
    fn from(n: BogusImplMember) -> Self {
        n.syntax
    }
}
impl From<BogusImplMember> for SyntaxElement {
    fn from(n: BogusImplMember) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusParameter {
    syntax: SyntaxNode,
}
impl Serialize for BogusParameter {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusParameter")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusParameter {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusParameter {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_PARAMETER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_PARAMETER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusParameter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusParameter")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusParameter> for SyntaxNode {
    fn from(n: BogusParameter) -> Self {
        n.syntax
    }
}
impl From<BogusParameter> for SyntaxElement {
    fn from(n: BogusParameter) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusPat {
    syntax: SyntaxNode,
}
impl Serialize for BogusPat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusPat")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusPat {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusPat {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_PAT as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_PAT
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusPat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusPat")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusPat> for SyntaxNode {
    fn from(n: BogusPat) -> Self {
        n.syntax
    }
}
impl From<BogusPat> for SyntaxElement {
    fn from(n: BogusPat) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusType {
    syntax: SyntaxNode,
}
impl Serialize for BogusType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusType")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusType {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusType {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_TYPE as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_TYPE
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusType")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusType> for SyntaxNode {
    fn from(n: BogusType) -> Self {
        n.syntax
    }
}
impl From<BogusType> for SyntaxElement {
    fn from(n: BogusType) -> Self {
        n.syntax.into()
    }
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BogusUseGroupItem {
    syntax: SyntaxNode,
}
impl Serialize for BogusUseGroupItem {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "BogusUseGroupItem")?;
        state.serialize_entry("items", &self.items().collect::<Vec<_>>())?;
        state.end()
    }
}
impl BogusUseGroupItem {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub const unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self { syntax }
    }
    pub fn items(&self) -> SyntaxElementChildren {
        support::elements(&self.syntax)
    }
}
impl AstNode for BogusUseGroupItem {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(BOGUS_USE_GROUP_ITEM as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == BOGUS_USE_GROUP_ITEM
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self { syntax })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.syntax
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax
    }
}
impl std::fmt::Debug for BogusUseGroupItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BogusUseGroupItem")
            .field("items", &DebugSyntaxElementChildren(self.items()))
            .finish()
    }
}
impl From<BogusUseGroupItem> for SyntaxNode {
    fn from(n: BogusUseGroupItem) -> Self {
        n.syntax
    }
}
impl From<BogusUseGroupItem> for SyntaxElement {
    fn from(n: BogusUseGroupItem) -> Self {
        n.syntax.into()
    }
}
mlkc_rowan::declare_node_union! { pub AnyBogusNode = Bogus | BogusClassMember | BogusDecl | BogusExpr | BogusImplMember | BogusParameter | BogusPat | BogusType | BogusUseGroupItem }
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct AdtFieldList {
    syntax_list: SyntaxList,
}
impl AdtFieldList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for AdtFieldList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ADT_FIELD_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ADT_FIELD_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for AdtFieldList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AdtFieldList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for AdtFieldList {
    type Language = Language;
    type Node = AdtField;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for AdtFieldList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("AdtFieldList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for AdtFieldList {
    type Item = SyntaxResult<AdtField>;
    type IntoIter = AstSeparatedListNodesIterator<Language, AdtField>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &AdtFieldList {
    type Item = SyntaxResult<AdtField>;
    type IntoIter = AstSeparatedListNodesIterator<Language, AdtField>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ArgumentList {
    syntax_list: SyntaxList,
}
impl ArgumentList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ArgumentList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ARGUMENT_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ARGUMENT_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ArgumentList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ArgumentList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for ArgumentList {
    type Language = Language;
    type Node = Expr;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ArgumentList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ArgumentList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for ArgumentList {
    type Item = SyntaxResult<Expr>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Expr>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &ArgumentList {
    type Item = SyntaxResult<Expr>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Expr>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct AttributeList {
    syntax_list: SyntaxList,
}
impl AttributeList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for AttributeList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(ATTRIBUTE_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == ATTRIBUTE_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for AttributeList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "AttributeList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstNodeList for AttributeList {
    type Language = Language;
    type Node = Attribute;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for AttributeList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("AttributeList ")?;
        f.debug_list().entries(self.iter()).finish()
    }
}
impl IntoIterator for &AttributeList {
    type Item = Attribute;
    type IntoIter = AstNodeListIterator<Language, Attribute>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for AttributeList {
    type Item = Attribute;
    type IntoIter = AstNodeListIterator<Language, Attribute>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ClassMemberList {
    syntax_list: SyntaxList,
}
impl ClassMemberList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ClassMemberList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CLASS_MEMBER_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CLASS_MEMBER_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ClassMemberList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ClassMemberList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstNodeList for ClassMemberList {
    type Language = Language;
    type Node = ClassMember;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ClassMemberList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClassMemberList ")?;
        f.debug_list().entries(self.iter()).finish()
    }
}
impl IntoIterator for &ClassMemberList {
    type Item = ClassMember;
    type IntoIter = AstNodeListIterator<Language, ClassMember>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for ClassMemberList {
    type Item = ClassMember;
    type IntoIter = AstNodeListIterator<Language, ClassMember>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ConstraintListInner {
    syntax_list: SyntaxList,
}
impl ConstraintListInner {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ConstraintListInner {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRAINT_LIST_INNER as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRAINT_LIST_INNER
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ConstraintListInner {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ConstraintListInner")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for ConstraintListInner {
    type Language = Language;
    type Node = Constraint;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ConstraintListInner {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConstraintListInner ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for ConstraintListInner {
    type Item = SyntaxResult<Constraint>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Constraint>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &ConstraintListInner {
    type Item = SyntaxResult<Constraint>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Constraint>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ConstructorList {
    syntax_list: SyntaxList,
}
impl ConstructorList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ConstructorList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(CONSTRUCTOR_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == CONSTRUCTOR_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ConstructorList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ConstructorList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for ConstructorList {
    type Language = Language;
    type Node = Constructor;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ConstructorList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConstructorList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for ConstructorList {
    type Item = SyntaxResult<Constructor>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Constructor>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &ConstructorList {
    type Item = SyntaxResult<Constructor>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Constructor>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct DerivingList {
    syntax_list: SyntaxList,
}
impl DerivingList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for DerivingList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(DERIVING_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == DERIVING_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for DerivingList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "DerivingList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for DerivingList {
    type Language = Language;
    type Node = DeriveEntry;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for DerivingList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("DerivingList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for DerivingList {
    type Item = SyntaxResult<DeriveEntry>;
    type IntoIter = AstSeparatedListNodesIterator<Language, DeriveEntry>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &DerivingList {
    type Item = SyntaxResult<DeriveEntry>;
    type IntoIter = AstSeparatedListNodesIterator<Language, DeriveEntry>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct DictionaryEntryList {
    syntax_list: SyntaxList,
}
impl DictionaryEntryList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for DictionaryEntryList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(DICTIONARY_ENTRY_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == DICTIONARY_ENTRY_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for DictionaryEntryList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "DictionaryEntryList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for DictionaryEntryList {
    type Language = Language;
    type Node = DictionaryEntry;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for DictionaryEntryList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("DictionaryEntryList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for DictionaryEntryList {
    type Item = SyntaxResult<DictionaryEntry>;
    type IntoIter = AstSeparatedListNodesIterator<Language, DictionaryEntry>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &DictionaryEntryList {
    type Item = SyntaxResult<DictionaryEntry>;
    type IntoIter = AstSeparatedListNodesIterator<Language, DictionaryEntry>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct IfArmList {
    syntax_list: SyntaxList,
}
impl IfArmList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for IfArmList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IF_ARM_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IF_ARM_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for IfArmList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "IfArmList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstNodeList for IfArmList {
    type Language = Language;
    type Node = IfArm;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for IfArmList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("IfArmList ")?;
        f.debug_list().entries(self.iter()).finish()
    }
}
impl IntoIterator for &IfArmList {
    type Item = IfArm;
    type IntoIter = AstNodeListIterator<Language, IfArm>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for IfArmList {
    type Item = IfArm;
    type IntoIter = AstNodeListIterator<Language, IfArm>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ImplMemberList {
    syntax_list: SyntaxList,
}
impl ImplMemberList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ImplMemberList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(IMPL_MEMBER_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == IMPL_MEMBER_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ImplMemberList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ImplMemberList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstNodeList for ImplMemberList {
    type Language = Language;
    type Node = ImplMember;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ImplMemberList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImplMemberList ")?;
        f.debug_list().entries(self.iter()).finish()
    }
}
impl IntoIterator for &ImplMemberList {
    type Item = ImplMember;
    type IntoIter = AstNodeListIterator<Language, ImplMember>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for ImplMemberList {
    type Item = ImplMember;
    type IntoIter = AstNodeListIterator<Language, ImplMember>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct LambdaParameterList {
    syntax_list: SyntaxList,
}
impl LambdaParameterList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for LambdaParameterList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(LAMBDA_PARAMETER_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == LAMBDA_PARAMETER_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for LambdaParameterList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "LambdaParameterList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for LambdaParameterList {
    type Language = Language;
    type Node = AnyParameter;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for LambdaParameterList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("LambdaParameterList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for LambdaParameterList {
    type Item = SyntaxResult<AnyParameter>;
    type IntoIter = AstSeparatedListNodesIterator<Language, AnyParameter>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &LambdaParameterList {
    type Item = SyntaxResult<AnyParameter>;
    type IntoIter = AstSeparatedListNodesIterator<Language, AnyParameter>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct MatchArmList {
    syntax_list: SyntaxList,
}
impl MatchArmList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for MatchArmList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(MATCH_ARM_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == MATCH_ARM_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for MatchArmList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "MatchArmList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstNodeList for MatchArmList {
    type Language = Language;
    type Node = MatchArm;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for MatchArmList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("MatchArmList ")?;
        f.debug_list().entries(self.iter()).finish()
    }
}
impl IntoIterator for &MatchArmList {
    type Item = MatchArm;
    type IntoIter = AstNodeListIterator<Language, MatchArm>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for MatchArmList {
    type Item = MatchArm;
    type IntoIter = AstNodeListIterator<Language, MatchArm>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ModuleItemList {
    syntax_list: SyntaxList,
}
impl ModuleItemList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ModuleItemList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(MODULE_ITEM_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == MODULE_ITEM_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ModuleItemList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ModuleItemList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstNodeList for ModuleItemList {
    type Language = Language;
    type Node = ModuleItem;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ModuleItemList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ModuleItemList ")?;
        f.debug_list().entries(self.iter()).finish()
    }
}
impl IntoIterator for &ModuleItemList {
    type Item = ModuleItem;
    type IntoIter = AstNodeListIterator<Language, ModuleItem>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for ModuleItemList {
    type Item = ModuleItem;
    type IntoIter = AstNodeListIterator<Language, ModuleItem>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct ParameterList {
    syntax_list: SyntaxList,
}
impl ParameterList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for ParameterList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PARAMETER_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PARAMETER_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for ParameterList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "ParameterList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for ParameterList {
    type Language = Language;
    type Node = AnyParameter;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for ParameterList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ParameterList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for ParameterList {
    type Item = SyntaxResult<AnyParameter>;
    type IntoIter = AstSeparatedListNodesIterator<Language, AnyParameter>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &ParameterList {
    type Item = SyntaxResult<AnyParameter>;
    type IntoIter = AstSeparatedListNodesIterator<Language, AnyParameter>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct PatternArgumentList {
    syntax_list: SyntaxList,
}
impl PatternArgumentList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for PatternArgumentList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(PATTERN_ARGUMENT_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == PATTERN_ARGUMENT_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for PatternArgumentList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "PatternArgumentList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for PatternArgumentList {
    type Language = Language;
    type Node = PatternArgument;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for PatternArgumentList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("PatternArgumentList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for PatternArgumentList {
    type Item = SyntaxResult<PatternArgument>;
    type IntoIter = AstSeparatedListNodesIterator<Language, PatternArgument>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &PatternArgumentList {
    type Item = SyntaxResult<PatternArgument>;
    type IntoIter = AstSeparatedListNodesIterator<Language, PatternArgument>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct TypeArgList {
    syntax_list: SyntaxList,
}
impl TypeArgList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for TypeArgList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_ARG_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_ARG_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for TypeArgList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeArgList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for TypeArgList {
    type Language = Language;
    type Node = Type;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for TypeArgList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("TypeArgList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for TypeArgList {
    type Item = SyntaxResult<Type>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Type>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &TypeArgList {
    type Item = SyntaxResult<Type>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Type>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct TypeList {
    syntax_list: SyntaxList,
}
impl TypeList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for TypeList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for TypeList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for TypeList {
    type Language = Language;
    type Node = Type;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for TypeList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("TypeList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for TypeList {
    type Item = SyntaxResult<Type>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Type>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &TypeList {
    type Item = SyntaxResult<Type>;
    type IntoIter = AstSeparatedListNodesIterator<Language, Type>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct TypeParameterList {
    syntax_list: SyntaxList,
}
impl TypeParameterList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for TypeParameterList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(TYPE_PARAMETER_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == TYPE_PARAMETER_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for TypeParameterList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "TypeParameterList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for TypeParameterList {
    type Language = Language;
    type Node = TypeParameter;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for TypeParameterList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("TypeParameterList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for TypeParameterList {
    type Item = SyntaxResult<TypeParameter>;
    type IntoIter = AstSeparatedListNodesIterator<Language, TypeParameter>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &TypeParameterList {
    type Item = SyntaxResult<TypeParameter>;
    type IntoIter = AstSeparatedListNodesIterator<Language, TypeParameter>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone, Eq, PartialEq, Hash)]
pub struct UseGroupItemList {
    syntax_list: SyntaxList,
}
impl UseGroupItemList {
    #[doc = r" Create an `AstNode` from a `SyntaxNode` without checking its kind"]
    #[doc = r""]
    #[doc = r" # Safety"]
    #[doc = r" This function must be guarded with a call to [`AstNode::can_cast`]"]
    #[doc = r" or a match on [`SyntaxNode::kind`]"]
    #[inline]
    pub unsafe fn new_unchecked(syntax: SyntaxNode) -> Self {
        Self {
            syntax_list: syntax.into_list(),
        }
    }
}
impl AstNode for UseGroupItemList {
    type Language = Language;
    const KIND_SET: SyntaxKindSet<Language> =
        SyntaxKindSet::from_raw(RawSyntaxKind(USE_GROUP_ITEM_LIST as u16));
    fn can_cast(kind: SyntaxKind) -> bool {
        kind == USE_GROUP_ITEM_LIST
    }
    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self {
                syntax_list: syntax.into_list(),
            })
        } else {
            None
        }
    }
    fn syntax(&self) -> &SyntaxNode {
        self.syntax_list.node()
    }
    fn into_syntax(self) -> SyntaxNode {
        self.syntax_list.into_node()
    }
}
impl Serialize for UseGroupItemList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_map(Some(2))?;
        state.serialize_entry("kind", "UseGroupItemList")?;
        state.serialize_entry("items", &self.iter().collect::<Vec<_>>())?;
        state.end()
    }
}
impl AstSeparatedList for UseGroupItemList {
    type Language = Language;
    type Node = UseGroupItem;
    fn syntax_list(&self) -> &SyntaxList {
        &self.syntax_list
    }
    fn into_syntax_list(self) -> SyntaxList {
        self.syntax_list
    }
}
impl Debug for UseGroupItemList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("UseGroupItemList ")?;
        f.debug_list().entries(self.elements()).finish()
    }
}
impl IntoIterator for UseGroupItemList {
    type Item = SyntaxResult<UseGroupItem>;
    type IntoIter = AstSeparatedListNodesIterator<Language, UseGroupItem>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl IntoIterator for &UseGroupItemList {
    type Item = SyntaxResult<UseGroupItem>;
    type IntoIter = AstSeparatedListNodesIterator<Language, UseGroupItem>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
#[derive(Clone)]
pub struct DebugSyntaxElementChildren(pub SyntaxElementChildren);
impl Debug for DebugSyntaxElementChildren {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.clone().0.map(DebugSyntaxElement))
            .finish()
    }
}
struct DebugSyntaxElement(SyntaxElement);
impl Debug for DebugSyntaxElement {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            SyntaxElement::Node(node) => {
                map_syntax_node ! (node . clone () , node => std :: fmt :: Debug :: fmt (& node , f))
            },
            SyntaxElement::Token(token) => Debug::fmt(token, f),
        }
    }
}

//! The vocabulary of the generated schema tables (`generated.rs`): one `Class` per settings class, one `Field` per
//! persisted key. The tables are data; `codec` interprets them.
//!
//! Ported from: `$TS packages/core/src/domain/models/schema.ts`.

/// The type of a persisted value, as the settings reference spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    /// `bool`.
    Bool,
    /// `int`, `long`, `byte`, `short` and the other integral types.
    Int,
    /// `float`, `double`, `decimal`: written as `3.0`, never `3`.
    Float,
    /// `string`, `DateTime`, `Guid`: kept as text.
    Str,
    /// A `System.Drawing` value or a type whose JSON shape is not fixed: kept untouched.
    Opaque,
    /// A plain enum, by name in [`ENUMS`](crate::generated::ENUMS).
    Enum(&'static str),
    /// A `[Flags]` enum, by name: stored as `"A, B"`.
    Flags(&'static str),
    /// A settings class, by name in [`CLASSES`](crate::generated::CLASSES).
    Object(&'static str),
    /// `List<T>` or `T[]`.
    List(&'static Ty),
    /// `Dictionary<string, T>`.
    Dict(&'static Ty),
}

/// The effective default of a field (the value after the original's constructors).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Def {
    /// No default: `null` for a reference type, no key for a number, flag or opaque value.
    Absent,
    /// A boolean literal.
    Bool(bool),
    /// An integer literal.
    Int(i64),
    /// A floating-point literal.
    Float(f64),
    /// A string, enum member or flag list (`"A, B"`).
    Str(&'static str),
    /// A symbolic default (a list built by a static member) resolved by hand: JSON text with the on-disk keys.
    Json(&'static str),
    /// `new Class()`: the defaults of that class.
    New(&'static str),
    /// `new Class() { Key = value }`: the defaults with those keys replaced.
    NewWith(&'static str, &'static [(&'static str, Def)]),
}

/// One persisted key of a settings class.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// The key as written in the JSON file (the original's property name).
    pub key: &'static str,
    /// The value type.
    pub ty: Ty,
    /// The effective default.
    pub default: Def,
    /// The original type is nullable: a stored `null` is kept as `null`.
    pub nullable: bool,
    /// The value moves to `SecureStore` (convention §13).
    pub secret: bool,
    /// `path`, `device` or `font`: kept raw on a cross-OS import and replaced at run time (flow 02 §10).
    pub kind: Option<&'static str>,
    /// The capability the key needs (`tray`, `update.self`, …), when the reference says `requires`.
    pub requires: Option<&'static str>,
    /// The reference marks the key inert on some platform; the text is in `platform`.
    pub inert: bool,
    /// The reference's platform text, verbatim (empty when the key is available everywhere).
    pub platform: &'static str,
}

/// A settings class and its persisted keys in the order the original writes them.
#[derive(Clone, Copy, Debug)]
pub struct Class {
    /// The class name.
    pub name: &'static str,
    /// The file the class belongs to (`ApplicationConfig`, `HotkeysConfig`, `UploadersConfig`, `History`, `Sxcu`).
    pub group: &'static str,
    /// The persisted keys.
    pub fields: &'static [Field],
}

/// An enum of the original with its numeric values.
#[derive(Clone, Copy, Debug)]
pub struct EnumDef {
    /// The enum name.
    pub name: &'static str,
    /// `[Flags]`: values combine as a bit mask.
    pub flags: bool,
    /// Member names in declaration order.
    pub members: &'static [&'static str],
    /// The numeric value of each member (same order).
    pub values: &'static [i64],
}

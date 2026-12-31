//! The machinery every object-shaped wrapper in this crate is built from:
//! a `macro_rules!` that writes the newtype, its conversions, and its
//! hand-shaped `Serialize`/`Deserialize` impls, plus the seed types that
//! carry strictness down into nested values.
//!
//! This is `macro_rules!`, not a derive: it pulls in no proc-macro crate
//! (rule S1), it produces exactly the visitor [serde's own
//! manual-implementation guide](https://docs.rs/serde/latest/serde/) shows
//! for a struct with named fields, and the generated code is the same for
//! all fourteen object types, which is what makes the strict-mode
//! guarantee (rule S13) hold uniformly rather than per hand-written copy.
//!
//! Each field is declared with a *mode* that fixes its wire behaviour:
//!
//! | mode | Rust field | serializes as | missing on deserialize |
//! |---|---|---|---|
//! | `req T` | `T` (a Serde-native type) | `T` | `missing_field` error (S9) |
//! | `opt T` | `Option<T>` | `T` or `null` | `None` |
//! | `dflt T` | `U: Default` read via `T: Into<U>` | `U` | `U::default()` |
//! | `reqw W` | the `hl7-core` type wrapper `W` wraps | `W`'s shape | `missing_field` error |
//! | `optw W` | `Option<…>` | `W`'s shape or `null` | `None` |
//! | `vecw W` | `Vec<…>` | array of `W`'s shape | `[]` |

use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, DeserializeSeed, Deserializer, SeqAccess, Visitor};
use serde::{Serialize, Serializer};

use crate::withheld::withhold;

/// Maximum object nesting depth accepted during deserialization, guarding
/// against stack overflow on formats without a built-in recursion limit.
pub(crate) const MAX_DEPTH: usize = 128;

const OBJECT_OR_NULL: &str = "an object or null";
const ARRAY_OF_OBJECTS: &str = "an array of objects";

/// Borrowed serialization for object wrappers so recursive trees serialize in
/// O(N) time and O(1) extra heap memory rather than cloning every subtree.
pub(crate) trait SerializeRef {
    type Inner;

    fn serialize_ref<S: Serializer>(inner: &Self::Inner, serializer: S) -> Result<S::Ok, S::Error>;
}

pub(crate) struct BorrowRef<'a, W: SerializeRef>(&'a W::Inner);

impl<W: SerializeRef> Serialize for BorrowRef<'_, W> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        W::serialize_ref(self.0, serializer)
    }
}

pub(crate) struct OptionRef<'a, W: SerializeRef>(pub(crate) Option<&'a W::Inner>);

impl<W: SerializeRef> Serialize for OptionRef<'_, W> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Some(inner) => serializer.serialize_some(&BorrowRef::<W>(inner)),
            None => serializer.serialize_none(),
        }
    }
}

pub(crate) struct SliceRef<'a, W: SerializeRef>(pub(crate) &'a [W::Inner]);

impl<W: SerializeRef> Serialize for SliceRef<'_, W> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(BorrowRef::<W>))
    }
}

/// A type that can be deserialized either tolerantly (unknown keys ignored,
/// rule S8) or strictly (unknown keys rejected, rule S13), chosen at the
/// call site. Every object wrapper implements it, which is how
/// [`Seed`] carries the caller's choice and remaining depth into nested values.
pub(crate) trait StrictDeserialize: Sized {
    fn deserialize_with<'de, D>(
        deserializer: D,
        strict: bool,
        depth: usize,
    ) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>;
}

pub(crate) fn ensure_field_empty<T, E: de::Error>(
    slot: Option<&T>,
    field: &'static str,
) -> Result<(), E> {
    if slot.is_some() {
        Err(E::duplicate_field(field))
    } else {
        Ok(())
    }
}

/// Deserializes one `T`, strictly or not, bounded by `depth`.
pub(crate) struct Seed<T> {
    strict: bool,
    depth: usize,
    marker: PhantomData<T>,
}

impl<T> Seed<T> {
    pub(crate) fn new(strict: bool, depth: usize) -> Seed<T> {
        Seed {
            strict,
            depth,
            marker: PhantomData,
        }
    }
}

impl<'de, T: StrictDeserialize> DeserializeSeed<'de> for Seed<T> {
    type Value = T;

    fn deserialize<D>(self, deserializer: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize_with(deserializer, self.strict, self.depth)
    }
}

/// Deserializes an `Option<T>` — `null` or absent is `None` — carrying the
/// strict flag and remaining depth into the `Some` case.
pub(crate) struct OptionSeed<T>(Seed<T>);

impl<T> OptionSeed<T> {
    pub(crate) fn new(strict: bool, depth: usize) -> OptionSeed<T> {
        OptionSeed(Seed::new(strict, depth))
    }
}

impl<'de, T: StrictDeserialize> DeserializeSeed<'de> for OptionSeed<T> {
    type Value = Option<T>;

    fn deserialize<D>(self, deserializer: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer
            .deserialize_option(self)
            .map_err(|error| withhold(error, OBJECT_OR_NULL))
    }
}

impl<'de, T: StrictDeserialize> Visitor<'de> for OptionSeed<T> {
    type Value = Option<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(OBJECT_OR_NULL)
    }

    fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
        Ok(None)
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
    {
        self.0.deserialize(deserializer).map(Some)
    }
}

/// Deserializes a `Vec<T>`, carrying the strict flag and depth into every element.
pub(crate) struct VecSeed<T> {
    strict: bool,
    depth: usize,
    marker: PhantomData<T>,
}

impl<T> VecSeed<T> {
    pub(crate) fn new(strict: bool, depth: usize) -> VecSeed<T> {
        VecSeed {
            strict,
            depth,
            marker: PhantomData,
        }
    }
}

impl<'de, T: StrictDeserialize> DeserializeSeed<'de> for VecSeed<T> {
    type Value = Vec<T>;

    fn deserialize<D>(self, deserializer: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer
            .deserialize_seq(self)
            .map_err(|error| withhold(error, ARRAY_OF_OBJECTS))
    }
}

impl<'de, T: StrictDeserialize> Visitor<'de> for VecSeed<T> {
    type Value = Vec<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(ARRAY_OF_OBJECTS)
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Vec<T>, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(Seed::<T>::new(self.strict, self.depth))? {
            items.push(item);
        }
        Ok(items)
    }
}

/// A struct field as a format names it: by name, borrowed from the input when
/// possible to avoid an allocation per key, or by its index in serialization
/// order, as a format that writes integers for field names does.
pub(crate) enum MapKey<'de> {
    Name(std::borrow::Cow<'de, str>),
    Index(u64),
}

impl MapKey<'_> {
    /// The field this names among `fields`. An index past the last gives
    /// `""`, which names no field and so is an unknown one.
    pub(crate) fn name(&self, fields: &[&'static str]) -> &str {
        match self {
            MapKey::Name(name) => name,
            MapKey::Index(index) => usize::try_from(*index)
                .ok()
                .and_then(|index| fields.get(index))
                .copied()
                .unwrap_or_default(),
        }
    }
}

impl<'de> serde::Deserialize<'de> for MapKey<'de> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct KeyVisitor;
        impl<'de> Visitor<'de> for KeyVisitor {
            type Value = MapKey<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a field name")
            }

            fn visit_borrowed_str<E: de::Error>(self, value: &'de str) -> Result<Self::Value, E> {
                Ok(MapKey::Name(std::borrow::Cow::Borrowed(value)))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(MapKey::Name(std::borrow::Cow::Owned(value.to_owned())))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(MapKey::Index(value))
            }
        }
        deserializer
            .deserialize_identifier(KeyVisitor)
            .map_err(|error| withhold(error, "a field name"))
    }
}

/// The one visitor type every object wrapper's `Deserialize` runs through;
/// the macro below writes a `Visitor` impl for `ObjectVisitor<W>` per
/// wrapper `W`.
pub(crate) struct ObjectVisitor<T> {
    pub(crate) strict: bool,
    pub(crate) depth: usize,
    marker: PhantomData<T>,
}

impl<T> ObjectVisitor<T> {
    pub(crate) fn new(strict: bool, depth: usize) -> ObjectVisitor<T> {
        ObjectVisitor {
            strict,
            depth,
            marker: PhantomData,
        }
    }
}

/// One field's contribution to `serialize`, its slot type while
/// deserializing, how it is read, and how it is finished — dispatched on
/// the mode word. See the module documentation for the table.
macro_rules! field {
    (@ser $state:ident, $key:literal, req $ty:ty, $val:expr) => {
        $state.serialize_field($key, &$val)?
    };
    (@ser $state:ident, $key:literal, opt $ty:ty, $val:expr) => {
        $state.serialize_field($key, &$val)?
    };
    (@ser $state:ident, $key:literal, dflt $ty:ty, $val:expr) => {
        $state.serialize_field($key, &$val)?
    };
    (@ser $state:ident, $key:literal, reqw $ty:ty, $val:expr) => {
        $state.serialize_field($key, &$crate::object::BorrowRef::<$ty>(&$val))?
    };
    (@ser $state:ident, $key:literal, optw $ty:ty, $val:expr) => {
        $state.serialize_field($key, &$crate::object::OptionRef::<$ty>($val.as_ref()))?
    };
    (@ser $state:ident, $key:literal, vecw $ty:ty, $val:expr) => {
        $state.serialize_field($key, &$crate::object::SliceRef::<$ty>(&$val))?
    };

    (@slot req $ty:ty) => { $ty };
    (@slot opt $ty:ty) => { Option<$ty> };
    (@slot dflt $ty:ty) => { $ty };
    (@slot reqw $ty:ty) => { $ty };
    (@slot optw $ty:ty) => { Option<$ty> };
    (@slot vecw $ty:ty) => { Vec<$ty> };

    (@read $map:ident, $strict:expr, $depth:expr, $key:literal, req $ty:ty) => {
        $map.next_value::<$ty>().map_err(|error| $crate::withheld::withhold(error, concat!("a valid \"", $key, "\"")))?
    };
    (@read $map:ident, $strict:expr, $depth:expr, $key:literal, opt $ty:ty) => {
        $map.next_value::<Option<$ty>>().map_err(|error| $crate::withheld::withhold(error, concat!("a valid \"", $key, "\"")))?
    };
    (@read $map:ident, $strict:expr, $depth:expr, $key:literal, dflt $ty:ty) => {
        $map.next_value::<$ty>().map_err(|error| $crate::withheld::withhold(error, concat!("a valid \"", $key, "\"")))?
    };
    (@read $map:ident, $strict:expr, $depth:expr, $key:literal, reqw $ty:ty) => {
        $map.next_value_seed($crate::object::Seed::<$ty>::new($strict, $depth))?
    };
    (@read $map:ident, $strict:expr, $depth:expr, $key:literal, optw $ty:ty) => {
        $map.next_value_seed($crate::object::OptionSeed::<$ty>::new($strict, $depth))?
    };
    (@read $map:ident, $strict:expr, $depth:expr, $key:literal, vecw $ty:ty) => {
        $map.next_value_seed($crate::object::VecSeed::<$ty>::new($strict, $depth))?
    };

    (@next $seq:ident, $strict:expr, $depth:expr, $key:literal, req $ty:ty) => {
        $seq.next_element::<$ty>().map_err(|error| $crate::withheld::withhold(error, concat!("a valid \"", $key, "\"")))?
    };
    (@next $seq:ident, $strict:expr, $depth:expr, $key:literal, opt $ty:ty) => {
        $seq.next_element::<Option<$ty>>().map_err(|error| $crate::withheld::withhold(error, concat!("a valid \"", $key, "\"")))?
    };
    (@next $seq:ident, $strict:expr, $depth:expr, $key:literal, dflt $ty:ty) => {
        $seq.next_element::<$ty>().map_err(|error| $crate::withheld::withhold(error, concat!("a valid \"", $key, "\"")))?
    };
    (@next $seq:ident, $strict:expr, $depth:expr, $key:literal, reqw $ty:ty) => {
        $seq.next_element_seed($crate::object::Seed::<$ty>::new($strict, $depth))?
    };
    (@next $seq:ident, $strict:expr, $depth:expr, $key:literal, optw $ty:ty) => {
        $seq.next_element_seed($crate::object::OptionSeed::<$ty>::new($strict, $depth))?
    };
    (@next $seq:ident, $strict:expr, $depth:expr, $key:literal, vecw $ty:ty) => {
        $seq.next_element_seed($crate::object::VecSeed::<$ty>::new($strict, $depth))?
    };

    (@finish $slot:ident, $key:literal, req $ty:ty) => {
        $slot.ok_or_else(|| serde::de::Error::missing_field($key))?
    };
    (@finish $slot:ident, $key:literal, opt $ty:ty) => {
        $slot.flatten()
    };
    (@finish $slot:ident, $key:literal, dflt $ty:ty) => {
        $slot.map(Into::into).unwrap_or_default()
    };
    (@finish $slot:ident, $key:literal, reqw $ty:ty) => {
        $slot.ok_or_else(|| serde::de::Error::missing_field($key))?.0
    };
    (@finish $slot:ident, $key:literal, optw $ty:ty) => {
        $slot.flatten().map(|w| w.0)
    };
    (@finish $slot:ident, $key:literal, vecw $ty:ty) => {
        $slot.unwrap_or_default().into_iter().map(|w| w.0).collect()
    };
}

/// Writes one object wrapper: the newtype, `From` both ways, `Deref`/
/// `DerefMut`, `Serialize` as an object with the listed keys in order, a
/// tolerant `Deserialize`, a strict `Deserialize` for `Strict<W>`, and the
/// [`StrictDeserialize`] impl that lets a parent carry strictness down.
macro_rules! object_wrapper {
    (
        $(#[$meta:meta])*
        $name:ident wraps $inner:path,
        expecting $expecting:literal,
        derive [$($derive:ident),* $(,)?],
        fields {
            $( $field:ident : $mode:ident $ty:ty => $key:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, $($derive),*)]
        pub struct $name(pub $inner);

        impl From<$inner> for $name {
            fn from(inner: $inner) -> $name {
                $name(inner)
            }
        }

        impl From<$name> for $inner {
            fn from(outer: $name) -> $inner {
                outer.0
            }
        }

        impl From<$crate::Strict<$name>> for $name {
            fn from(outer: $crate::Strict<$name>) -> $name {
                outer.0
            }
        }

        impl std::ops::Deref for $name {
            type Target = $inner;

            fn deref(&self) -> &$inner {
                &self.0
            }
        }

        impl std::ops::DerefMut for $name {
            fn deref_mut(&mut self) -> &mut $inner {
                &mut self.0
            }
        }

        const _: () = {
            const FIELDS: &[&str] = &[$($key),+];

            impl $crate::object::SerializeRef for $name {
                type Inner = $inner;

                fn serialize_ref<S>(inner: &$inner, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: serde::Serializer,
                {
                    use serde::ser::SerializeStruct;
                    let mut state = serializer.serialize_struct(stringify!($name), FIELDS.len())?;
                    $( field!(@ser state, $key, $mode $ty, inner.$field); )+
                    state.end()
                }
            }

            impl serde::Serialize for $name {
                fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                where
                    S: serde::Serializer,
                {
                    <$name as $crate::object::SerializeRef>::serialize_ref(&self.0, serializer)
                }
            }

            impl<'de> serde::de::Visitor<'de> for $crate::object::ObjectVisitor<$name> {
                type Value = $name;

                fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                    formatter.write_str($expecting)
                }

                fn visit_map<V>(self, mut map: V) -> Result<$name, V::Error>
                where
                    V: serde::de::MapAccess<'de>,
                {
                    $( let mut $field: Option<field!(@slot $mode $ty)> = None; )+

                    while let Some(key) = map.next_key::<$crate::object::MapKey<'de>>()? {
                        match key.name(FIELDS) {
                            $(
                                $key => {
                                    $crate::object::ensure_field_empty::<_, V::Error>($field.as_ref(), $key)?;
                                    $field = Some(field!(@read map, self.strict, self.depth, $key, $mode $ty));
                                }
                            )+
                            _ if self.strict => {
                                return Err($crate::withheld::unknown_field(FIELDS));
                            }
                            _ => {
                                let _ = map.next_value::<serde::de::IgnoredAny>()?;
                            }
                        }
                    }

                    // A `path` fragment cannot open a struct literal, so
                    // the value is built from its `Default` and assigned
                    // field by field; every wrapped type derives `Default`.
                    let mut inner = <$inner>::default();
                    $( inner.$field = field!(@finish $field, $key, $mode $ty); )+
                    Ok($name(inner))
                }

                /// A non-self-describing format (`bincode`, `postcard`)
                /// hands the fields over in the order they are serialized
                /// (rule S17); every one must be there, whatever its mode.
                fn visit_seq<A>(self, mut seq: A) -> Result<$name, A::Error>
                where
                    A: serde::de::SeqAccess<'de>,
                {
                    $(
                        let Some(value) = field!(@next seq, self.strict, self.depth, $key, $mode $ty) else {
                            // The field's position, counted without arithmetic.
                            let index = FIELDS.iter().take_while(|key| **key != $key).count();
                            return Err(serde::de::Error::invalid_length(index, &self));
                        };
                        let $field: Option<field!(@slot $mode $ty)> = Some(value);
                    )+
                    let mut inner = <$inner>::default();
                    $( inner.$field = field!(@finish $field, $key, $mode $ty); )+
                    Ok($name(inner))
                }
            }

            impl $crate::object::StrictDeserialize for $name {
                fn deserialize_with<'de, D>(
                    deserializer: D,
                    strict: bool,
                    depth: usize,
                ) -> Result<$name, D::Error>
                where
                    D: serde::Deserializer<'de>,
                {
                    let Some(remaining) = depth.checked_sub(1) else {
                        return Err(serde::de::Error::custom("nesting depth limit exceeded"));
                    };
                    deserializer
                    .deserialize_struct(
                        stringify!($name),
                        FIELDS,
                        $crate::object::ObjectVisitor::<$name>::new(strict, remaining),
                    )
                    .map_err(|error| $crate::withheld::withhold(error, $expecting))
                }
            }

            impl<'de> serde::Deserialize<'de> for $name {
                fn deserialize<D>(deserializer: D) -> Result<$name, D::Error>
                where
                    D: serde::Deserializer<'de>,
                {
                    <$name as $crate::object::StrictDeserialize>::deserialize_with(
                        deserializer,
                        false,
                        $crate::object::MAX_DEPTH,
                    )
                }
            }

            impl<'de> serde::Deserialize<'de> for $crate::Strict<$name> {
                /// See [`Strict`](crate::Strict) (rule S13): an unrecognized
                /// key, here or in any nested object, is an error, which does
                /// not quote the key, rather than being ignored.
                fn deserialize<D>(deserializer: D) -> Result<$crate::Strict<$name>, D::Error>
                where
                    D: serde::Deserializer<'de>,
                {
                    <$name as $crate::object::StrictDeserialize>::deserialize_with(
                        deserializer,
                        true,
                        $crate::object::MAX_DEPTH,
                    )
                    .map($crate::Strict)
                }
            }
        };
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ii;

    #[test]
    fn seed_visitors_name_the_container_shape_they_require() {
        let map = serde::de::value::MapDeserializer::<_, serde::de::value::Error>::new(
            std::iter::empty::<(String, String)>(),
        );
        let error = OptionSeed::<Ii>::new(false, MAX_DEPTH)
            .deserialize(map)
            .unwrap_err();
        assert!(error.to_string().contains("object or null"), "{error}");

        // A visitor used on its own says the same.
        let seed = OptionSeed::<Ii>::new(false, MAX_DEPTH);
        let expected: &dyn de::Expected = &seed;
        assert_eq!(expected.to_string(), OBJECT_OR_NULL);
        let seed = VecSeed::<Ii>::new(false, MAX_DEPTH);
        let expected: &dyn de::Expected = &seed;
        assert_eq!(expected.to_string(), ARRAY_OF_OBJECTS);

        let scalar = serde::de::value::BoolDeserializer::<serde::de::value::Error>::new(true);
        let error = VecSeed::<Ii>::new(false, MAX_DEPTH)
            .deserialize(scalar)
            .unwrap_err();
        assert!(error.to_string().contains("array of objects"), "{error}");

        let error = serde_json::from_str::<Ii>("[]").unwrap_err();
        assert!(error.to_string().contains("II object"), "{error}");
        assert!(serde_json::from_str::<MapKey>("true").is_err());
        let escaped: MapKey = serde_json::from_str(r#""\u006b""#).unwrap();
        assert_eq!(escaped.name(&[]), "k");
    }

    #[test]
    fn optional_seed_accepts_the_deserializer_unit_form() {
        let value: Result<Option<Ii>, serde::de::value::Error> =
            serde::de::Visitor::visit_unit(OptionSeed::<Ii>::new(false, MAX_DEPTH));
        let value = value.unwrap();
        assert!(value.is_none());
    }

    #[test]
    fn deeply_nested_elements_are_rejected_without_stack_overflow() {
        let mut element = hl7_core::v3::xml::Element::default();
        for _ in 0..=MAX_DEPTH {
            element = hl7_core::v3::xml::Element {
                children: vec![element],
                ..hl7_core::v3::xml::Element::default()
            };
        }
        let bytes = postcard::to_allocvec(&crate::Element(element)).unwrap();
        let error = postcard::from_bytes::<crate::Element>(&bytes).unwrap_err();
        assert_eq!(error, postcard::Error::SerdeDeCustom);

        let ii = Ii(hl7_core::v3::Ii {
            root: "1.2.3".to_string(),
            extension: Some("42".to_string()),
        });
        let full = serde_json::to_vec(&ii).unwrap();
        for limit in 0..full.len() {
            let mut buf = vec![0_u8; limit];
            assert!(serde_json::to_writer(buf.as_mut_slice(), &ii).is_err());
        }
        for bad in [
            "{1:2}",
            r#"{"root":"a","root":"b"}"#,
            r#"{"extra":invalid}"#,
        ] {
            assert!(serde_json::from_str::<Ii>(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
mod map_key_tests {
    use super::*;
    use serde::Deserialize as _;
    use serde::de::{IntoDeserializer, value::Error};

    // A format can consult the visitor before our error redaction runs.
    // The public wrong-type error uses a separate, fixed description.
    #[test]
    fn the_key_visitor_describes_the_expected_input() {
        struct Probe;

        impl<'de> Deserializer<'de> for Probe {
            type Error = Error;

            fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
                let expected: &dyn de::Expected = &visitor;
                assert_eq!(expected.to_string(), "a field name");
                visitor.visit_borrowed_str("key")
            }

            serde::forward_to_deserialize_any! {
                bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes
                byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct
                map struct enum identifier ignored_any
            }
        }

        assert_eq!(MapKey::deserialize(Probe).unwrap().name(&[]), "key");
    }

    #[test]
    fn a_key_that_is_not_text_says_what_was_expected() {
        let flag: serde::de::value::BoolDeserializer<Error> = true.into_deserializer();
        let error = MapKey::deserialize(flag)
            .err()
            .expect("a boolean is not a field name");
        assert!(error.to_string().contains("a field name"), "{error}");
    }
}

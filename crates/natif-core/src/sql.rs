use std::fmt;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde::de::value::{Error, MapDeserializer, SeqDeserializer};
use serde::de::{Deserializer, IntoDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer, forward_to_deserialize_any};

use crate::native::Bytes;

const LARGEST: i64 = 1 << 53;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum SqlValue {
    #[default]
    Null,
    Whole(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl Serialize for SqlValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Whole(number) if (-LARGEST..=LARGEST).contains(number) => {
                serializer.serialize_i64(*number)
            }
            Self::Text(text) => serializer.serialize_str(text),
            Self::Whole(number) => serializer.collect_map([("whole", number.to_string())]),
            Self::Real(number) => serializer.collect_map([("real", number.to_string())]),
            Self::Bytes(bytes) => {
                serializer.collect_map([("bytes", BASE64_STANDARD.encode(bytes))])
            }
        }
    }
}

impl<'de> Deserialize<'de> for SqlValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Reader)
    }
}

struct Reader;

impl<'de> Visitor<'de> for Reader {
    type Value = SqlValue;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a value of a database")
    }

    fn visit_unit<E>(self) -> Result<SqlValue, E> {
        Ok(SqlValue::Null)
    }

    fn visit_i64<E>(self, number: i64) -> Result<SqlValue, E> {
        Ok(SqlValue::Whole(number))
    }

    fn visit_u64<E>(self, number: u64) -> Result<SqlValue, E> {
        Ok(SqlValue::Whole(number.cast_signed()))
    }

    fn visit_str<E>(self, text: &str) -> Result<SqlValue, E> {
        Ok(SqlValue::Text(text.into()))
    }

    fn visit_string<E>(self, text: String) -> Result<SqlValue, E> {
        Ok(SqlValue::Text(text))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<SqlValue, A::Error> {
        use serde::de::Error;
        let (kind, text) = map
            .next_entry::<String, String>()?
            .ok_or_else(|| A::Error::custom("an empty value"))?;
        let value = match kind.as_str() {
            "whole" => text.parse().ok().map(SqlValue::Whole),
            "real" => text.parse().ok().map(SqlValue::Real),
            _ => BASE64_STANDARD.decode(&text).ok().map(SqlValue::Bytes),
        };
        value.ok_or_else(|| A::Error::custom("an unknown value"))
    }
}

macro_rules! from_numbers {
    ($($type:ty)*) => {
        $(impl From<$type> for SqlValue {
            fn from(number: $type) -> Self {
                let number = i64::try_from(number);
                Self::Whole(number.expect("this number is too large for a database"))
            }
        })*
    };
}

from_numbers!(i8 i16 i32 i64 isize u8 u16 u32 u64 usize);

impl From<bool> for SqlValue {
    fn from(value: bool) -> Self {
        Self::Whole(value.into())
    }
}

impl From<f64> for SqlValue {
    fn from(number: f64) -> Self {
        Self::Real(number)
    }
}

impl From<f32> for SqlValue {
    fn from(number: f32) -> Self {
        Self::Real(number.into())
    }
}

impl From<&str> for SqlValue {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl From<String> for SqlValue {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<Bytes> for SqlValue {
    fn from(bytes: Bytes) -> Self {
        Self::Bytes(bytes.0)
    }
}

impl<T: Into<SqlValue>> From<Option<T>> for SqlValue {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

pub trait Params {
    fn values(self) -> Vec<SqlValue>;
}

impl Params for () {
    fn values(self) -> Vec<SqlValue> {
        vec![]
    }
}

impl<T: Into<SqlValue>> Params for Vec<T> {
    fn values(self) -> Vec<SqlValue> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Into<SqlValue>, const COUNT: usize> Params for [T; COUNT] {
    fn values(self) -> Vec<SqlValue> {
        self.into_iter().map(Into::into).collect()
    }
}

macro_rules! tuple_params {
    ($($name:ident)+) => {
        impl<$($name: Into<SqlValue>),+> Params for ($($name,)+) {
            #[allow(non_snake_case)]
            fn values(self) -> Vec<SqlValue> {
                let ($($name,)+) = self;
                vec![$($name.into()),+]
            }
        }
    };
}

tuple_params!(A);
tuple_params!(A B);
tuple_params!(A B C);
tuple_params!(A B C D);
tuple_params!(A B C D E);
tuple_params!(A B C D E F);
tuple_params!(A B C D E F G);
tuple_params!(A B C D E F G H);
tuple_params!(A B C D E F G H I);
tuple_params!(A B C D E F G H I J);
tuple_params!(A B C D E F G H I J K);
tuple_params!(A B C D E F G H I J K L);

impl<'de> IntoDeserializer<'de> for SqlValue {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl SqlValue {
    fn read_json<'de, V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        use serde::de::Error as _;
        let Self::Text(text) = self else {
            return self.deserialize_any(visitor);
        };
        let json: serde_json::Value = serde_json::from_str(&text).map_err(Error::custom)?;
        json.deserialize_any(visitor).map_err(Error::custom)
    }
}

impl<'de> Deserializer<'de> for SqlValue {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self {
            Self::Null => visitor.visit_unit(),
            Self::Whole(number) => visitor.visit_i64(number),
            Self::Real(number) => visitor.visit_f64(number),
            Self::Text(text) => visitor.visit_string(text),
            Self::Bytes(bytes) => visitor.visit_string(BASE64_STANDARD.encode(bytes)),
        }
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self {
            Self::Whole(number @ 0..=1) => visitor.visit_bool(number == 1),
            value => value.deserialize_any(visitor),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self {
            Self::Null => visitor.visit_none(),
            value => visitor.visit_some(value),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        match self {
            Self::Text(text) => visitor.visit_enum(text.into_deserializer()),
            value => value.deserialize_any(visitor),
        }
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.read_json(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.read_json(visitor)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.read_json(visitor)
    }

    forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        unit unit_struct tuple tuple_struct identifier ignored_any
    }
}

pub struct Row<'a> {
    pub columns: &'a [String],
    pub values: Vec<SqlValue>,
}

impl Row<'_> {
    fn first(self) -> SqlValue {
        self.values.into_iter().next().unwrap_or(SqlValue::Null)
    }
}

macro_rules! from_first_column {
    ($($name:ident)*) => {
        $(fn $name<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            self.first().$name(visitor)
        })*
    };
}

impl<'de> Deserializer<'de> for Row<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let names = self.columns.iter().cloned();
        visitor.visit_map(MapDeserializer::new(names.zip(self.values)))
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_seq(SeqDeserializer::new(self.values.into_iter()))
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.first().deserialize_enum(name, variants, visitor)
    }

    from_first_column! {
        deserialize_bool deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64
        deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64 deserialize_f32
        deserialize_f64 deserialize_char deserialize_str deserialize_string deserialize_option
    }

    forward_to_deserialize_any! {
        i128 u128 bytes byte_buf unit unit_struct tuple_struct map struct identifier ignored_any
    }
}

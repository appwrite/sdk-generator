//! Serde serialization into Twig values.

use super::{Array, Key, Value};
use crate::error::Error;
use serde::ser::{
    Error as _, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant,
};
use serde::{Serialize, Serializer as SerdeSerializer};
use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

const MAX_VALUE_DEPTH: usize = 128;
const FIELD_KEY_CACHE: usize = 32;

thread_local! {
    /// Keys of recently serialized struct fields, by the address and length of their `'static`
    /// name: a list of structs then shares one key allocation per field instead of one per item.
    static FIELD_KEYS: RefCell<Vec<((usize, usize), Key)>> = const { RefCell::new(Vec::new()) };
}

fn field_key(name: &'static str) -> Key {
    let id = (name.as_ptr() as usize, name.len());
    FIELD_KEYS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, key)) = cache.iter().find(|(known, _)| *known == id) {
            return key.clone();
        }
        let key = Key::from_str_normalized(name);
        if cache.len() == FIELD_KEY_CACHE {
            cache.clear();
        }
        cache.push((id, key.clone()));
        key
    })
}

impl Value {
    /// Converts any Serde-serializable value to a Twig value.
    ///
    /// Integers outside `i64` become floats, mirroring PHP integer overflow; precision is lost
    /// for magnitudes above 2^53.
    pub fn from_serialize<T: Serialize + ?Sized>(value: &T) -> Result<Value, Error> {
        value
            .serialize(ValueSerializer { depth: 0 })
            .map_err(|error| error.0)
    }
}

impl Array {
    /// Converts a Serde map or struct to a Twig array context.
    ///
    /// Integers outside `i64` become floats, mirroring PHP integer overflow; precision is lost
    /// for magnitudes above 2^53. Returns an error when the serialized root is not an array.
    pub fn from_serialize<T: Serialize + ?Sized>(value: &T) -> Result<Array, Error> {
        let Value::Array(array) = Value::from_serialize(value)? else {
            return Err(Error::runtime(
                "Expected a map or struct for template context.",
            ));
        };
        Ok(Arc::try_unwrap(array).unwrap_or_else(|a| (*a).clone()))
    }
}

#[derive(Debug)]
struct SerError(Error);

impl fmt::Display for SerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
impl std::error::Error for SerError {}
impl serde::ser::Error for SerError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(Error::runtime(message.to_string()))
    }
}

#[derive(Clone, Copy)]
struct ValueSerializer {
    depth: usize,
}

impl ValueSerializer {
    fn child(self) -> Result<Self, SerError> {
        if self.depth >= MAX_VALUE_DEPTH {
            return Err(SerError::custom(format!(
                "Maximum serialized value nesting depth ({MAX_VALUE_DEPTH}) exceeded."
            )));
        }
        Ok(Self {
            depth: self.depth + 1,
        })
    }
}

macro_rules! integer_methods {
    ($($method:ident($ty:ty, $value:ident) => $body:expr;)*) => {$(
        fn $method(self, $value: $ty) -> Result<Value, SerError> { Ok($body) }
    )*};
}
macro_rules! simple_methods {
    ($($method:ident($($arg:ident: $ty:ty),*) => $body:expr;)*) => {$(
        fn $method(self, $($arg: $ty),*) -> Result<Value, SerError> { Ok($body) }
    )*};
}

impl SerdeSerializer for ValueSerializer {
    type Ok = Value;
    type Error = SerError;
    type SerializeSeq = SequenceBuilder;
    type SerializeTuple = SequenceBuilder;
    type SerializeTupleStruct = SequenceBuilder;
    type SerializeTupleVariant = TupleVariantBuilder;
    type SerializeMap = MapBuilder;
    type SerializeStruct = StructBuilder;
    type SerializeStructVariant = StructVariantBuilder;

    simple_methods! {
        serialize_bool(value: bool) => Value::Bool(value);
        serialize_f32(value: f32) => Value::Float(f64::from(value));
        serialize_f64(value: f64) => Value::Float(value);
        serialize_char(value: char) => Value::str(value.to_string());
        serialize_str(value: &str) => Value::str(value);
        serialize_none() => Value::Null;
        serialize_unit() => Value::Null;
        serialize_unit_struct(_name: &'static str) => Value::Null;
    }
    integer_methods! {
        serialize_i8(i8, value) => Value::Int(i64::from(value));
        serialize_i16(i16, value) => Value::Int(i64::from(value));
        serialize_i32(i32, value) => Value::Int(i64::from(value));
        serialize_i64(i64, value) => Value::Int(value);
        serialize_u8(u8, value) => Value::Int(i64::from(value));
        serialize_u16(u16, value) => Value::Int(i64::from(value));
        serialize_u32(u32, value) => Value::Int(i64::from(value));
    }
    fn serialize_i128(self, value: i128) -> Result<Value, SerError> {
        Ok(i64::try_from(value).map_or_else(|_| Value::Float(value as f64), Value::Int))
    }
    fn serialize_u64(self, value: u64) -> Result<Value, SerError> {
        Ok(i64::try_from(value).map_or_else(|_| Value::Float(value as f64), Value::Int))
    }
    fn serialize_u128(self, value: u128) -> Result<Value, SerError> {
        Ok(i64::try_from(value).map_or_else(|_| Value::Float(value as f64), Value::Int))
    }
    fn serialize_bytes(self, bytes: &[u8]) -> Result<Value, SerError> {
        Ok(Value::list(
            bytes.iter().map(|byte| Value::Int(i64::from(*byte))),
        ))
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Value, SerError> {
        value.serialize(self.child()?)
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<Value, SerError> {
        Ok(Value::str(variant))
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Value, SerError> {
        value.serialize(self.child()?)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Value, SerError> {
        Ok(variant_value(variant, value.serialize(self.child()?)?))
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<SequenceBuilder, SerError> {
        Ok(SequenceBuilder::new(self.child()?, len.unwrap_or(0)))
    }
    fn serialize_tuple(self, len: usize) -> Result<SequenceBuilder, SerError> {
        Ok(SequenceBuilder::new(self.child()?, len))
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<SequenceBuilder, SerError> {
        Ok(SequenceBuilder::new(self.child()?, len))
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<TupleVariantBuilder, SerError> {
        let wrapper_depth = self.child()?;
        Ok(TupleVariantBuilder {
            variant,
            sequence: SequenceBuilder::new(wrapper_depth.child()?, len),
        })
    }
    fn serialize_map(self, len: Option<usize>) -> Result<MapBuilder, SerError> {
        Ok(MapBuilder::new(self.child()?, len.unwrap_or(0)))
    }
    fn serialize_struct(self, _name: &'static str, len: usize) -> Result<StructBuilder, SerError> {
        Ok(StructBuilder::new(self.child()?, len))
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<StructVariantBuilder, SerError> {
        let wrapper_depth = self.child()?;
        Ok(StructVariantBuilder {
            variant,
            fields: StructBuilder::new(wrapper_depth.child()?, len),
        })
    }
}

struct SequenceBuilder {
    values: Array,
    depth: ValueSerializer,
}
impl SequenceBuilder {
    fn new(depth: ValueSerializer, capacity: usize) -> Self {
        Self {
            values: Array::with_capacity(capacity),
            depth,
        }
    }
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.values.push(value.serialize(self.depth)?);
        Ok(())
    }
    fn finish(self) -> Value {
        Value::array(self.values)
    }
}
impl SerializeSeq for SequenceBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    fn end(self) -> Result<Value, SerError> {
        Ok(self.finish())
    }
}
impl SerializeTuple for SequenceBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    fn end(self) -> Result<Value, SerError> {
        Ok(self.finish())
    }
}
impl SerializeTupleStruct for SequenceBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.push(value)
    }
    fn end(self) -> Result<Value, SerError> {
        Ok(self.finish())
    }
}

struct TupleVariantBuilder {
    variant: &'static str,
    sequence: SequenceBuilder,
}
impl SerializeTupleVariant for TupleVariantBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        self.sequence.push(value)
    }
    fn end(self) -> Result<Value, SerError> {
        Ok(variant_value(self.variant, self.sequence.finish()))
    }
}

struct MapBuilder {
    values: Array,
    pending_key: Option<Key>,
    depth: ValueSerializer,
}
impl MapBuilder {
    fn new(depth: ValueSerializer, capacity: usize) -> Self {
        Self {
            values: Array::with_capacity(capacity),
            pending_key: None,
            depth,
        }
    }
    fn finish(self) -> Result<Value, SerError> {
        if self.pending_key.is_some() {
            return Err(SerError::custom("Map ended without a value for its key."));
        }
        Ok(Value::array(self.values))
    }
}
impl SerializeMap for MapBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), SerError> {
        if self.pending_key.is_some() {
            return Err(SerError::custom(
                "Map serialized a key before its previous value.",
            ));
        }
        self.pending_key = Some(match key.serialize(self.depth)? {
            Value::Int(value) => Key::Int(value),
            Value::Str(value) => Key::from_str_normalized(&value),
            _ => return Err(SerError::custom("Map keys must be strings or integers.")),
        });
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        let key = self
            .pending_key
            .take()
            .ok_or_else(|| SerError::custom("Map serialized a value without a key."))?;
        self.values.insert(key, value.serialize(self.depth)?);
        Ok(())
    }
    fn end(self) -> Result<Value, SerError> {
        self.finish()
    }
}

struct StructBuilder {
    values: Array,
    depth: ValueSerializer,
}
impl StructBuilder {
    fn new(depth: ValueSerializer, capacity: usize) -> Self {
        Self {
            values: Array::with_capacity(capacity),
            depth,
        }
    }
    fn field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.values
            .insert(field_key(key), value.serialize(self.depth)?);
        Ok(())
    }
    fn finish(self) -> Value {
        Value::array(self.values)
    }
}
impl SerializeStruct for StructBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.field(key, value)
    }
    fn end(self) -> Result<Value, SerError> {
        Ok(self.finish())
    }
}

struct StructVariantBuilder {
    variant: &'static str,
    fields: StructBuilder,
}
impl SerializeStructVariant for StructVariantBuilder {
    type Ok = Value;
    type Error = SerError;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.fields.field(key, value)
    }
    fn end(self) -> Result<Value, SerError> {
        Ok(variant_value(self.variant, self.fields.finish()))
    }
}

fn variant_value(variant: &'static str, value: Value) -> Value {
    let mut values = Array::with_capacity(1);
    values.insert_str(variant, value);
    Value::array(values)
}

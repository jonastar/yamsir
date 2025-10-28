use std::io::{Cursor, Read};

use serde::{Deserializer, Serializer, forward_to_deserialize_any};

use crate::error::Error;

mod error;

pub enum Value {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    List(Vec<Value>),
    Compound(std::collections::HashMap<String, Value>),
    ByteArray(Vec<i8>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

const TAG_END: u8 = 0x00;
const TAG_BYTE: u8 = 0x01;
const TAG_SHORT: u8 = 0x02;
const TAG_INT: u8 = 0x03;
const TAG_LONG: u8 = 0x04;
const TAG_FLOAT: u8 = 0x05;
const TAG_DOUBLE: u8 = 0x06;
const TAG_BYTE_ARRAY: u8 = 0x07;
const TAG_STRING: u8 = 0x08;
const TAG_LIST: u8 = 0x09;
const TAG_COMPOUND: u8 = 0x0A;
const TAG_INT_ARRAY: u8 = 0x0B;
const TAG_LONG_ARRAY: u8 = 0x0C;

pub struct NbtDeserializer {
    data: Cursor<Vec<u8>>,
}

impl NbtDeserializer {
    pub fn new(data: Vec<u8>) -> Self {
        NbtDeserializer {
            data: Cursor::new(data),
        }
    }

    fn peek_byte(&self) -> Result<u8, Error> {
        let pos = self.data.position();
        let inner = self.data.get_ref();
        let byte = inner.get(pos as usize).ok_or(Error::Eof)?;
        Ok(*byte)
    }

    fn read_byte(&mut self) -> Result<u8, Error> {
        let pos = self.data.position();
        let inner = self.data.get_ref();
        let byte = *inner.get(pos as usize).ok_or(Error::Eof)?;
        self.data.set_position(pos + 1);

        Ok(byte)
    }

    fn read_bytes(&mut self, len: usize) -> Result<Vec<u8>, Error> {
        let mut buf = vec![0u8; len];
        self.data.read_exact(&mut buf).map_err(|_| Error::Eof)?;
        Ok(buf)
    }

    fn read_bytes_fixed<const N: usize>(&mut self, buf: &mut [u8; N]) -> Result<(), Error> {
        self.data.read_exact(buf).map_err(|_| Error::Eof)
    }

    fn read_short(&mut self) -> Result<i16, Error> {
        let mut buf = [0u8; 2];
        self.read_bytes_fixed(&mut buf)?;
        Ok(i16::from_be_bytes(buf))
    }

    fn read_int(&mut self) -> Result<i32, Error> {
        let mut buf = [0u8; 4];
        self.read_bytes_fixed(&mut buf)?;
        Ok(i32::from_be_bytes(buf))
    }

    fn deserialize_known_tag<'de, V>(&mut self, visitor: V, tag: u8) -> Result<V::Value, Error>
    where
        V: serde::de::Visitor<'de>,
    {
        match tag {
            TAG_BYTE => {
                let b = self.read_byte()?;
                visitor.visit_i8(b as i8)
            }
            TAG_SHORT => {
                let value = self.read_short()?;
                visitor.visit_i16(value)
            }
            TAG_INT => {
                let value = self.read_int()?;
                visitor.visit_i32(value)
            }
            TAG_LONG => {
                let mut buf = [0u8; 8];
                self.read_bytes_fixed(&mut buf)?;
                let value = i64::from_be_bytes(buf);
                visitor.visit_i64(value)
            }
            TAG_FLOAT => {
                let mut buf = [0u8; 4];
                self.read_bytes_fixed(&mut buf)?;
                let value = f32::from_be_bytes(buf);
                visitor.visit_f32(value)
            }
            TAG_DOUBLE => {
                let mut buf = [0u8; 8];
                self.read_bytes_fixed(&mut buf)?;
                let value = f64::from_be_bytes(buf);
                visitor.visit_f64(value)
            }
            TAG_BYTE_ARRAY => {
                let len = self.read_int()?;
                let vec = self.read_bytes(len as usize)?;
                visitor.visit_bytes(&vec)
            }
            TAG_STRING => {
                let len = self.read_short()?.cast_unsigned();
                let vec = self.read_bytes(len as usize)?;
                visitor.visit_string(
                    String::from_utf8(vec)
                        .map_err(|err| Error::Custom(format!("Invalid UTF-8 sequence: {}", err)))?,
                )
            }
            TAG_LIST => {
                let tag = self.read_byte()?;
                let len = self.read_int()?;
                visitor.visit_seq(SingleTypeSeqAccess {
                    deserializer: self,
                    remaining: len as usize,
                    tag,
                })
            }
            TAG_COMPOUND => visitor.visit_map(MapAccess::new(self)),
            TAG_INT_ARRAY => {
                let len = self.read_int()?;
                visitor.visit_seq(SingleTypeSeqAccess {
                    deserializer: self,
                    remaining: len as usize,
                    tag: TAG_INT,
                })
            }
            TAG_LONG_ARRAY => {
                let len = self.read_int()?;
                visitor.visit_seq(SingleTypeSeqAccess {
                    deserializer: self,
                    remaining: len as usize,
                    tag: TAG_LONG,
                })
            }
            _ => Err(Error::Custom(format!("Unsupported NBT tag: 0x{:02X}", tag))),
        }
    }
}

impl<'de> Deserializer<'de> for &mut NbtDeserializer {
    type Error = Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        let tag = self.read_byte()?;
        self.deserialize_known_tag(visitor, tag)
    }

    fn deserialize_bool<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        let tag = self.read_byte()?;
        if tag != TAG_BYTE {
            return Err(Error::Custom(format!(
                "Expected TAG_Byte for bool, found tag {}",
                tag
            )));
        }

        let b = self.read_byte()?;
        visitor.visit_bool(b != 0)
    }

    forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }

    // Implement required methods here
}

struct SingleTypeSeqAccess<'a> {
    deserializer: &'a mut NbtDeserializer,
    tag: u8,
    remaining: usize,
}

impl<'de, 'a> serde::de::SeqAccess<'de> for SingleTypeSeqAccess<'a> {
    type Error = Error;

    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>, Self::Error>
    where
        T: serde::de::DeserializeSeed<'de>,
    {
        if self.remaining == 0 {
            return Ok(None);
        }

        self.remaining -= 1;
        Ok(Some(seed.deserialize(&mut KnownTagDeserializer {
            deserializer: self.deserializer,
            tag: self.tag,
        })?))
    }
}

struct KnownTagDeserializer<'a> {
    deserializer: &'a mut NbtDeserializer,
    tag: u8,
}

impl<'de, 'a> Deserializer<'de> for &mut KnownTagDeserializer<'a> {
    type Error = Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        self.deserializer.deserialize_known_tag(visitor, self.tag)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

struct MapAccess<'a> {
    deserializer: &'a mut NbtDeserializer,
    ended: bool,
    value_tag: Option<u8>,
}

impl<'a> MapAccess<'a> {
    fn new(deserializer: &'a mut NbtDeserializer) -> Self {
        MapAccess {
            deserializer,
            ended: false,
            value_tag: None,
        }
    }
}

impl<'de, 'a> serde::de::MapAccess<'de> for MapAccess<'a> {
    type Error = Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error>
    where
        K: serde::de::DeserializeSeed<'de>,
    {
        if self.ended {
            return Ok(None);
        }

        let tag = self.deserializer.read_byte()?;
        if tag == TAG_END {
            self.ended = true;
            return Ok(None);
        }

        self.value_tag = Some(tag);

        // deserialize the field name
        Ok(Some(seed.deserialize(&mut KnownTagDeserializer {
            deserializer: self.deserializer,
            tag: TAG_STRING,
        })?))
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::DeserializeSeed<'de>,
    {
        let tag = self.value_tag.take().ok_or(Error::Custom(
            "next_value_seed called before next_key_seed".to_string(),
        ))?;
        seed.deserialize(&mut KnownTagDeserializer {
            deserializer: self.deserializer,
            tag,
        })
    }
}

pub struct NbtSerializer {
    output: Vec<u8>,
}

impl NbtSerializer {
    pub fn new() -> Self {
        NbtSerializer { output: Vec::new() }
    }
}

impl Serializer for &mut NbtSerializer {
    type Ok = ();
    type Error = Error;

    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_bool(self, v: bool) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_BYTE);
        self.output.push(if v { 1 } else { 0 });
        Ok(())
    }

    fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_BYTE);
        self.output.push(v as u8);
        Ok(())
    }

    fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_SHORT);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_INT);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_LONG);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_BYTE);
        self.output.push(v);
        Ok(())
    }

    fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_SHORT);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_INT);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_LONG);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_f32(self, v: f32) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_FLOAT);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_f64(self, v: f64) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_DOUBLE);
        self.output.extend_from_slice(&v.to_be_bytes());
        Ok(())
    }

    fn serialize_char(self, v: char) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_STRING);
        let start_slice = self.output.len();
        let len = v.len_utf8();
        for _ in 0..len {
            self.output.push(0);
        }

        v.encode_utf8(&mut self.output[start_slice..]);
        Ok(())
    }

    fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_STRING);
        let len = v.len() as i16;
        self.output.extend_from_slice(&len.to_be_bytes());
        self.output.extend_from_slice(v.as_bytes());
        Ok(())
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Self::Ok, Self::Error> {
        self.output.push(TAG_BYTE_ARRAY);
        let len = v.len() as i32;
        self.output.extend_from_slice(&len.to_be_bytes());
        self.output.extend_from_slice(v);
        Ok(())
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        todo!()
    }

    fn serialize_some<T>(self, value: &T) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + serde::Serialize,
    {
        todo!()
    }

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        todo!()
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<Self::Ok, Self::Error> {
        todo!()
    }

    fn serialize_unit_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        todo!()
    }

    fn serialize_newtype_struct<T>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + serde::Serialize,
    {
        todo!()
    }

    fn serialize_newtype_variant<T>(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + serde::Serialize,
    {
        todo!()
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        todo!()
    }

    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        todo!()
    }

    fn serialize_tuple_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        todo!()
    }

    fn serialize_tuple_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        todo!()
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        todo!()
    }

    fn serialize_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        todo!()
    }

    fn serialize_struct_variant(
        self,
        name: &'static str,
        variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        todo!()
    }
}

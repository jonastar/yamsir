use std::{
    io::{Read, Write},
    u32,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub trait NetType {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self>
    where
        Self: Sized;

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()>;
}

// Simple macro to turn structs of packet data into packet structs with networkdata implemented
macro_rules! define_network_object {
    ($name:ident, { $($field:ident: $type:ty),* $(,)? })  => {
        #[derive(Debug, Clone, ::serde::Serialize, ::serde::Deserialize)]
        pub struct $name {
            $( pub $field: $type, )*
        }

        impl $crate::networkdata::NetType for $name {
            fn read_from_buffer<R: ::std::io::Read>(buffer: &mut R) -> anyhow::Result<Self> {
                Ok($name {
                    $( $field: <$type as $crate::networkdata::NetType>::read_from_buffer(buffer)?, )*
                })
            }

            fn write_to_buffer<W: ::std::io::Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
                $( self.$field.write_to_buffer(buffer)?; )*
                Ok(())
            }
        }
    };
}
pub(crate) use define_network_object;

macro_rules! define_network_newtype {
    ($name:ident, $inner:ty) => {
        #[derive(Debug, Clone, ::serde::Serialize, ::serde::Deserialize)]
        pub struct $name(pub $inner);

        impl $crate::networkdata::NetType for $name {
            fn read_from_buffer<T: ::std::io::Read>(buffer: &mut T) -> anyhow::Result<Self> {
                let inner = <$inner as $crate::networkdata::NetType>::read_from_buffer(buffer)?;
                Ok($name(inner))
            }

            fn write_to_buffer<T: ::std::io::Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
                self.0.write_to_buffer(buffer)
            }
        }
    };
}
pub(crate) use define_network_newtype;

macro_rules! define_network_unit_type {
    ($name:ident) => {
        #[derive(Debug, Clone, ::serde::Serialize, ::serde::Deserialize)]
        pub struct $name;

        impl $crate::networkdata::NetType for $name {
            fn read_from_buffer<T: ::std::io::Read>(_buffer: &mut T) -> anyhow::Result<Self> {
                Ok($name)
            }

            fn write_to_buffer<T: ::std::io::Write>(&self, _buffer: &mut T) -> anyhow::Result<()> {
                Ok(())
            }
        }
    };
}

pub(crate) use define_network_unit_type;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VarInt(pub i32);

impl NetType for VarInt {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        let mut num_read = 0;
        let mut result = 0;
        loop {
            let mut read_byte = [0u8; 1];
            buffer
                .read_exact(&mut read_byte)
                .map_err(|e: std::io::Error| {
                    anyhow::anyhow!("Failed to read VarInt byte: {}", e)
                })?;
            let value = (read_byte[0] & 0b01111111) as i32;
            result |= value << (7 * num_read);

            num_read += 1;
            if num_read > 5 {
                return Err(anyhow::anyhow!("VarInt is too big"));
            }
            if (read_byte[0] & 0b10000000) == 0 {
                break;
            }
        }

        Ok(VarInt(result))
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        let mut value = self.0 as u32;
        loop {
            let mut temp = (value & 0b01111111) as u8;
            value >>= 7;
            if value != 0 {
                temp |= 0b10000000;
            }
            buffer
                .write_all(&[temp])
                .map_err(|e| anyhow::anyhow!("Failed to write VarInt byte: {}", e))?;
            if value == 0 {
                break;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BlockPosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl NetType for BlockPosition {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        let mut read_buf = [0u8; 8];
        buffer
            .read_exact(&mut read_buf)
            .map_err(|e| anyhow::anyhow!("Failed to read BlockPosition bytes: {}", e))?;
        let val = i64::read_from_buffer(buffer)?;

        let x = val >> 38;
        let y = val << 52 >> 52;
        let z = val << 26 >> 38;

        Ok(BlockPosition {
            x: x as i32,
            y: y as i32,
            z: z as i32,
        })
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        let num = ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF);

        num.write_to_buffer(buffer)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrefixedString<const MAX_LENGTH: usize = 1_000_000>(pub String);

impl<const MAX_LENGTH: usize> NetType for PrefixedString<MAX_LENGTH> {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        /*

        Maximum length of n characters, which varies by context.
        The encoding used on the wire is regular UTF-8, not Java's "slight modification".
        However, the length of the string for purposes of the length limit is its number of UTF-16 code units,
        that is, scalar values > U+FFFF are counted as two.

        Up to n × 3 bytes can be used to encode a UTF-8 string comprising n code units when converted to UTF-16,
        and both of those limits are checked. Maximum n value is 32767. The + 3 is due to the max size of a valid length VarInt.

        */

        let length_varint = VarInt::read_from_buffer(buffer)?;
        let length = length_varint.0 as usize;
        if length > (MAX_LENGTH * 3) + 3 {
            return Err(anyhow::anyhow!("Invalid string length: {}", length));
        }

        if length == 0 {
            return Ok(PrefixedString(String::new()));
        }

        let mut read_buf = vec![0u8; length];
        buffer
            .read_exact(&mut read_buf)
            .map_err(|e| anyhow::anyhow!("Failed to read string bytes: {}", e))?;

        let string = String::from_utf8(read_buf)
            .map_err(|e| anyhow::anyhow!("Failed to convert bytes to string: {}", e))?;

        Ok(PrefixedString(string))
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        let string_bytes = self.0.as_bytes();
        let length = string_bytes.len();

        let length_varint = VarInt(length as i32);
        length_varint.write_to_buffer(buffer)?;

        buffer
            .write_all(string_bytes)
            .map_err(|e| anyhow::anyhow!("Failed to write string bytes: {}", e))?;

        Ok(())
    }
}

macro_rules! impl_primitives {
    ($($t:ty),*) => {
        $(
            impl NetType for $t {
                fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
                    let mut read_buf = [0u8; std::mem::size_of::<$t>()];
                    buffer
                        .read_exact(&mut read_buf)
                        .map_err(|e| anyhow::anyhow!("Failed to read {} bytes: {}", stringify!($t), e))?;
                    Ok(<$t>::from_be_bytes(read_buf))
                }

                fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
                    let bytes = self.to_be_bytes();
                    buffer
                        .write_all(&bytes)
                        .map_err(|e| anyhow::anyhow!("Failed to write {} bytes: {}", stringify!($t), e))?;
                    Ok(())
                }
            }
        )*
    };
}

impl_primitives!(i8, u8, i16, u16, i32, f32, f64, u32, u64, i64, u128);

impl NetType for bool {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        let byte = u8::read_from_buffer(buffer)?;
        Ok(byte != 0)
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        let byte = if *self { 1u8 } else { 0u8 };
        byte.write_to_buffer(buffer)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PrefixedArray<T, const MAX_LENGTH: usize = { usize::MAX }>(pub Vec<T>);

impl<T: Clone, const MAX_LENGTH: usize> Clone for PrefixedArray<T, MAX_LENGTH> {
    fn clone(&self) -> Self {
        PrefixedArray(self.0.clone())
    }
}

impl<T: NetType, const MAX_LENGTH: usize> NetType for PrefixedArray<T, MAX_LENGTH> {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        let length_varint = VarInt::read_from_buffer(buffer)?;
        let length = length_varint.0 as usize;

        if length > MAX_LENGTH {
            return Err(anyhow::anyhow!("Invalid vec length: {}", length));
        }

        let mut items = Vec::with_capacity(length);
        for _ in 0..length {
            let item = T::read_from_buffer(buffer)?;
            items.push(item);
        }
        Ok(PrefixedArray(items))
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        let length_varint = VarInt(self.0.len() as i32);
        length_varint.write_to_buffer(buffer)?;

        for item in &self.0 {
            item.write_to_buffer(buffer)?;
        }
        Ok(())
    }
}

define_network_newtype!(UUID, u128);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrefixedOption<T>(pub Option<T>);

impl<T: NetType> NetType for PrefixedOption<T> {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self>
    where
        Self: Sized,
    {
        let is_some = bool::read_from_buffer(buffer)?;
        if is_some {
            let value = T::read_from_buffer(buffer)?;
            Ok(PrefixedOption(Some(value)))
        } else {
            Ok(PrefixedOption(None))
        }
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        match &self.0 {
            Some(value) => {
                true.write_to_buffer(buffer)?;
                value.write_to_buffer(buffer)?;
            }
            None => {
                false.write_to_buffer(buffer)?;
            }
        }
        Ok(())
    }
}

define_network_newtype!(Identifier, PrefixedString<32767>);

impl Identifier {
    pub fn from_string(s: impl Into<String>) -> Self {
        Self(PrefixedString(s.into()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

// TODO NBT implementation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextComponent;

impl NetType for TextComponent {
    fn read_from_buffer<T: Read>(_buffer: &mut T) -> anyhow::Result<Self> {
        Ok(TextComponent)
    }

    fn write_to_buffer<T: Write>(&self, _buffer: &mut T) -> anyhow::Result<()> {
        Ok(())
    }
}

impl<L: NetType, R: NetType> NetType for Either<L, R> {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        let flag = bool::read_from_buffer(buffer)?;
        if flag {
            let left = L::read_from_buffer(buffer)?;
            Ok(Either::Left(left))
        } else {
            let right = R::read_from_buffer(buffer)?;
            Ok(Either::Right(right))
        }
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        match self {
            Either::Left(left) => {
                true.write_to_buffer(buffer)?;
                left.write_to_buffer(buffer)?;
            }
            Either::Right(right) => {
                false.write_to_buffer(buffer)?;
                right.write_to_buffer(buffer)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonString<T, const MAX_SIZE: usize>(T);

impl<T: Serialize + DeserializeOwned, const MAX_SIZE: usize> NetType for JsonString<T, MAX_SIZE> {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        let prefixed_string = PrefixedString::<MAX_SIZE>::read_from_buffer(buffer)?;
        let json_str = prefixed_string.0;
        let value: T = serde_json::from_str(&json_str)
            .map_err(|e| anyhow::anyhow!("Failed to parse JSON string: {}", e))?;
        Ok(JsonString(value))
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        let json_str = serde_json::to_string(&self.0)
            .map_err(|e| anyhow::anyhow!("Failed to serialize to JSON string: {}", e))?;
        let prefixed_string = PrefixedString::<MAX_SIZE>(json_str);
        prefixed_string.write_to_buffer(buffer)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_read_varint() {
        use super::NetType;
        use std::io::Cursor;

        let mut cursor = Cursor::new(vec![0b10101100, 0b00000010]);
        let varint = super::VarInt::read_from_buffer(&mut cursor).unwrap();
        assert_eq!(varint.0, 300);
    }

    #[test]
    fn test_write_varint() {
        use super::NetType;
        use std::io::Cursor;

        let number = 300;
        let varint = super::VarInt(number);
        let mut buffer = Vec::new();
        varint.write_to_buffer(&mut buffer).unwrap();
        let read = super::VarInt::read_from_buffer(&mut Cursor::new(buffer)).unwrap();
        assert_eq!(read.0, number);
    }
}

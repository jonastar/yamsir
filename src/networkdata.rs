use std::io::{Read, Write};

use serde::{Deserialize, Serialize};

pub trait NetworkData {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self>
    where
        Self: Sized;

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()>;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VarInt(pub i32);

impl NetworkData for VarInt {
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

impl NetworkData for String {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        let s = LimitedString::<1_000_000>::read_from_buffer(buffer)?;
        Ok(s.0)
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        let limited_string = LimitedString::<1_000_000>(self.clone());
        limited_string.write_to_buffer(buffer)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitedString<const MAX_LENGTH: usize>(pub String);

impl<const MAX_LENGTH: usize> NetworkData for LimitedString<MAX_LENGTH> {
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
            return Ok(LimitedString(String::new()));
        }

        let mut read_buf = vec![0u8; length];
        buffer
            .read_exact(&mut read_buf)
            .map_err(|e| anyhow::anyhow!("Failed to read string bytes: {}", e))?;

        let string = String::from_utf8(read_buf)
            .map_err(|e| anyhow::anyhow!("Failed to convert bytes to string: {}", e))?;

        Ok(LimitedString(string))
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
            impl NetworkData for $t {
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

impl NetworkData for bool {
    fn read_from_buffer<T: Read>(buffer: &mut T) -> anyhow::Result<Self> {
        let byte = u8::read_from_buffer(buffer)?;
        Ok(byte != 0)
    }

    fn write_to_buffer<T: Write>(&self, buffer: &mut T) -> anyhow::Result<()> {
        let byte = if *self { 1u8 } else { 0u8 };
        byte.write_to_buffer(buffer)
    }
}

impl<T: NetworkData> NetworkData for Vec<T> {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        let length_varint = VarInt::read_from_buffer(buffer)?;
        let length = length_varint.0 as usize;

        let mut items = Vec::with_capacity(length);
        for _ in 0..length {
            let item = T::read_from_buffer(buffer)?;
            items.push(item);
        }
        Ok(items)
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        let length_varint = VarInt(self.len() as i32);
        length_varint.write_to_buffer(buffer)?;

        for item in self {
            item.write_to_buffer(buffer)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LimitedVec<T, const MAX_LENGTH: usize>(Vec<T>);

impl<T: Clone, const MAX_LENGTH: usize> Clone for LimitedVec<T, MAX_LENGTH> {
    fn clone(&self) -> Self {
        LimitedVec(self.0.clone())
    }
}

impl<T: NetworkData, const MAX_LENGTH: usize> NetworkData for LimitedVec<T, MAX_LENGTH> {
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
        Ok(LimitedVec(items))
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UUID(pub u128);

impl NetworkData for UUID {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        let uuid_bytes = u128::read_from_buffer(buffer)?;
        Ok(UUID(uuid_bytes))
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        self.0.write_to_buffer(buffer)
    }
}

impl<T: NetworkData> NetworkData for Option<T> {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self>
    where
        Self: Sized,
    {
        let is_some = bool::read_from_buffer(buffer)?;
        if is_some {
            let value = T::read_from_buffer(buffer)?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        match self {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: UUID,
    pub name: LimitedString<16>,
    pub properties: LimitedVec<GameProfileProperty, 16>,
}

impl NetworkData for GameProfile {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        Ok(GameProfile {
            id: NetworkData::read_from_buffer(buffer)?,
            name: NetworkData::read_from_buffer(buffer)?,
            properties: NetworkData::read_from_buffer(buffer)?,
        })
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        self.id.write_to_buffer(buffer)?;
        self.name.write_to_buffer(buffer)?;
        self.properties.write_to_buffer(buffer)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfileProperty {
    pub name: LimitedString<64>,
    pub value: LimitedString<32767>,
    pub signature: Option<LimitedString<256>>,
}

impl NetworkData for GameProfileProperty {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        Ok(GameProfileProperty {
            name: NetworkData::read_from_buffer(buffer)?,
            value: NetworkData::read_from_buffer(buffer)?,
            signature: NetworkData::read_from_buffer(buffer)?,
        })
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        self.name.write_to_buffer(buffer)?;
        self.value.write_to_buffer(buffer)?;
        self.signature.write_to_buffer(buffer)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identifier(pub String);

impl NetworkData for Identifier {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        let s = LimitedString::<32767>::read_from_buffer(buffer)?;
        Ok(Identifier(s.0))
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        let limited_string = LimitedString::<32767>(self.0.clone());
        limited_string.write_to_buffer(buffer)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_read_varint() {
        use super::NetworkData;
        use std::io::Cursor;

        let mut cursor = Cursor::new(vec![0b10101100, 0b00000010]);
        let varint = super::VarInt::read_from_buffer(&mut cursor).unwrap();
        assert_eq!(varint.0, 300);
    }

    #[test]
    fn test_write_varint() {
        use super::NetworkData;
        use std::io::Cursor;

        let number = 300;
        let varint = super::VarInt(number);
        let mut buffer = Vec::new();
        varint.write_to_buffer(&mut buffer).unwrap();
        let read = super::VarInt::read_from_buffer(&mut Cursor::new(buffer)).unwrap();
        assert_eq!(read.0, number);
    }
}

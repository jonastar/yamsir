pub mod networkdata;
pub mod packets;
pub mod protocols;

macro_rules! define_protocol {
    ($name:ident, [$(($variant:ident, $type:ty, $id:expr) ),*])  => {
        // ignore unused import warning
        #[allow(unused_imports)]
        use crate::networkdata::*;

        #[derive(Debug, Clone, ::serde::Serialize, ::serde::Deserialize)]
        pub enum $name {
            $( $variant($type), )*
        }

        impl $name {

            pub fn from_buffer<R: ::std::io::Read>(packet_id: $crate::networkdata::VarInt, buffer: &mut R) -> anyhow::Result<Self> {
                match packet_id.0 {
                    $($id => {
                        let data = <$type>::read_from_buffer(buffer)?;
                        Ok($name::$variant(data))
                    },)*
                    _ => Err(anyhow::anyhow!("Unknown packet ID: {}", packet_id.0)),
                }
            }

            pub fn get_packet_id(&self) -> i32 {
                match self {
                    $( $name::$variant(_) => $id, )*
                }
            }

            pub fn name(&self) -> &'static str {
                match self {
                    $( $name::$variant(_) => stringify!($variant), )*
                }
            }
        }

        impl $crate::networkdata::NetType for $name {
            fn read_from_buffer<R: ::std::io::Read>(buffer: &mut R) -> anyhow::Result<Self> {
                let packet_id = $crate::networkdata::VarInt::read_from_buffer(buffer)?;
                Self::from_buffer(packet_id, buffer)
            }

            fn write_to_buffer<W: ::std::io::Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
                let packet_id = self.get_packet_id();
                VarInt(packet_id).write_to_buffer(buffer)?;
                match self {
                    $( $name::$variant(data) => {
                        data.write_to_buffer(buffer)
                    }, )*
                }
            }
        }
    };
}

pub(crate) use define_protocol;

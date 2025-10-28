use serde::{Deserialize, Serialize};

use crate::networkdata::{JsonString, define_network_object, define_network_unit_type};

define_network_unit_type!(PacketStatusRequest);

define_network_object!(PacketStatusResponse,{
    json_response: JsonString<StatusJson, 32767>,
});

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusJson {
    pub description: String, // Text component json actually, but string is valid
    #[serde(rename = "enforcesSecureChat")]
    pub enforces_secure_chat: bool,
    pub favicon: String,
    pub players: StatusPlayers,
    pub version: StatusVersion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusVersion {
    pub name: String,
    pub protocol: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusPlayers {
    pub max: i64,
    pub online: i64,
    pub sample: Vec<StatusPlayersSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusPlayersSample {
    pub id: String, // UUID as string
    pub name: String,
}

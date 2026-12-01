// iot/backend: ttn.rs
// Copyright (C) 2026 iot/backend Project Contributors
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.
// ttn.rs

//! Models of data sent to / received from "The Things Network".

pub use link::Link;

pub mod link;

//--------------------

use std::collections::HashMap;

//####################
//# - struct: Join
//####################
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct Join {
    pub end_device_ids: EndDeviceIds,
    pub correlation_ids: Vec<String>,
    pub join_accept: JoinAccept,
}
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct JoinAccept {
    pub session_key_id: Option<String>,
    pub received_at: Option<String>,
    #[serde(default)]
    pub attributes: HashMap<String, String>,
}

//####################
//# - struct: Uplink
//####################
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct Uplink {
    pub end_device_ids: EndDeviceIds,
    pub correlation_ids: Vec<String>,
    pub uplink_message: UplinkMessage,
}

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct EndDeviceIds {
    pub device_id: String,
    pub application_ids: ApplicationIds,
    pub dev_eui: Option<String>,
    pub join_eui: Option<String>,
    pub dev_addr: Option<String>,
}
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct ApplicationIds {
    pub application_id: String,
}

#[serde_with::serde_as]
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct UplinkMessage {
    pub session_key_id: Option<String>,
    pub f_port: u8,
    #[serde_as(as = "serde_with::base64::Base64")]
    pub frm_payload: bytes::Bytes,
    pub rx_metadata: Vec<RxMetadata>,
    pub settings: Option<TxSettings>,
}
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct RxMetadata {
    pub gateway_ids: GatewayIds,
    pub time: Option<String>,
    pub timestamp: Option<u32>,
    pub rssi: Option<f32>,
    pub channel_rssi: Option<f32>,
    pub snr: Option<f32>,
    pub uplink_token: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct GatewayIds {
    pub gateway_id: String,
    pub eui: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct TxSettings {
    pub data_rate: Option<DataRate>,
    pub coding_rate: Option<String>,
    pub frequency: String,
    pub timestamp: Option<u32>,
    pub time: Option<String>,
}
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct DataRate {
    pub lora: Option<LoraDataRate>,
}
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
pub struct LoraDataRate {
    #[serde(default)]
    pub bandwidth: u32,
    #[serde(default)]
    pub spreading_factor: u32,
    pub coding_rate: Option<String>,
}

//####################
//# - struct: Downlink
//####################
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Downlink {
    pub downlinks: Vec<DownlinkMessage>,
}

#[serde_with::serde_as]
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct DownlinkMessage {
    pub f_port: u8,
    #[serde_as(as = "serde_with::base64::Base64")]
    pub frm_payload: bytes::Bytes,
    pub priority: String,
}

//####################
//# - struct: TTN-MQTT Topic
//####################
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MqttTopicKind {
    Join,
    Up,
    DownQueued,
    DownSent,
    DownAck,
    DownNack,
    DownFailed,
    ServiceData,
    LocationSolved,
}

#[derive(Debug)]
#[allow(dead_code)]
pub struct MqttTopic<'a> {
    pub app_id: &'a str,
    pub tenant_id: Option<&'a str>, // None on The Things Stack Open Source
    pub dev_id: &'a str,
    pub kind: MqttTopicKind, // Err(raw suffix) for unrecognised topics
}

impl<'a> MqttTopic<'a> {
    /// `v3/{app_id}[@{tenant_id}]/devices/{dev_id}/{topic_kind...}`
    #[tracing::instrument(level = tracing::Level::INFO)]
    pub fn parse(topic: &'a str) -> Result<Self, ParseTopicStringError> {
        let mut parts = topic.splitn(5, '/');

        // `v3`: Required to exist.
        if parts
            .next()
            .ok_or(ParseTopicStringError::SplitOnSlashFailed)?
            != "v3"
        {
            Err(ParseTopicStringError::TopicRootNotV3)?;
        }

        // `{app_id}[@{tenant_id}]`: Parse and split w/optional tenant.
        let app_id_and_tenant_id = parts
            .next()
            .ok_or(ParseTopicStringError::SplitOnSlashTooShort)?;
        let (app_id, tenant_id) = app_id_and_tenant_id
            .split_once('@')
            .map(|(app_id, tenant_id)| (app_id, Some(tenant_id)))
            .unwrap_or((app_id_and_tenant_id, None));

        // `devices`: Required to exist.
        if parts
            .next()
            .ok_or(ParseTopicStringError::SplitOnSlashTooShort)?
            != "devices"
        {
            Err(ParseTopicStringError::ThirdSubtopicNotDevices)?;
        }

        // `{dev_id}`: Parse TTN device ID.
        let dev_id = parts
            .next()
            .ok_or(ParseTopicStringError::SplitOnSlashTooShort)?;

        // `{dev_id}`: Parse TTN topic kinds.
        let kind = match parts
            .next()
            .ok_or(ParseTopicStringError::SplitOnSlashTooShort)?
        {
            "join" => MqttTopicKind::Join,
            "up" => MqttTopicKind::Up,
            "down/queued" => MqttTopicKind::DownQueued,
            "down/sent" => MqttTopicKind::DownSent,
            "down/ack" => MqttTopicKind::DownAck,
            "down/nack" => MqttTopicKind::DownNack,
            "down/failed" => MqttTopicKind::DownFailed,
            "service/data" => MqttTopicKind::ServiceData,
            "location/solved" => MqttTopicKind::LocationSolved,
            _ => Err(ParseTopicStringError::TtnMessageUnknown)?,
        };

        Ok(Self {
            app_id,
            tenant_id,
            dev_id,
            kind,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ParseTopicStringError {
    #[error(
        "unable to parse TTN-MQQT topic string into non-empty sequence by splitting over the `/` delimiter"
    )]
    SplitOnSlashFailed,
    #[error(
        "unable to parse TTN-MQQT topic, since the first subtopic (ex. '/first/second/third') is not 'v3'"
    )]
    TopicRootNotV3,
    #[error(
        "unable to parse TTN-MQQT topic into sequence of sufficient length, by splitting over the `/` delimiter"
    )]
    SplitOnSlashTooShort,
    #[error(
        "unable to parse TTN-MQTT topic, since the third subtopic (ex. '/first/second/third') is not 'devices'"
    )]
    ThirdSubtopicNotDevices,
    #[error("unable to parse TTN-MQQT topic, since the last subtopic is not a known TTN message")]
    TtnMessageUnknown,
}

//####################
//# - struct: TTN Message
//####################
#[derive(Debug)]
pub enum Message<'a> {
    Join,
    Up {
        topic: MqttTopic<'a>,
        //app_id: String,
        //tenant_id: Option<String>,
        //dev_id: String,
        uplink: Uplink,
    },
    DownQueued,
    DownSent,
    DownAck,
    DownNack,
    DownFailed,
    ServiceData,
    LocationSolved,
}

impl<'a> Message<'a> {
    pub fn parse_publish_msg(
        publish_msg: &'a rumqttc::Publish,
    ) -> Result<Self, ParseMqttPublishError> {
        let ttn_topic = MqttTopic::parse(&publish_msg.topic)?;
        match ttn_topic.kind {
            MqttTopicKind::Join => Ok(Self::Join),
            MqttTopicKind::Up => Ok(Self::Up {
                topic: ttn_topic,
                uplink: serde_json::from_slice(&publish_msg.payload)
                    .map_err(ParseMqttPublishError::ParseUplink)?,
            }),
            MqttTopicKind::DownQueued => Ok(Self::DownQueued),
            MqttTopicKind::DownSent => Ok(Self::DownSent),
            MqttTopicKind::DownAck => Ok(Self::DownAck),
            MqttTopicKind::DownNack => Ok(Self::DownNack),
            MqttTopicKind::DownFailed => Ok(Self::DownFailed),
            MqttTopicKind::ServiceData => Ok(Self::ServiceData),
            MqttTopicKind::LocationSolved => Ok(Self::LocationSolved),
        }
        // TODO: Actually parse every message type.
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ParseMqttPublishError {
    #[error(transparent)]
    ParseTopicString(#[from] ParseTopicStringError),

    #[error("unable to parse uplink payload")]
    ParseUplink(#[from] serde_json::Error),
}

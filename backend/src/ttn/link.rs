// iot/backend: link.rs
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

use super::{Downlink, Message};

//####################
//# - struct: Link to "The Things Network"
//####################
/// Active link to "The Things Network".
pub struct Link {
    mqtt_client: rumqttc::AsyncClient,
    mqtt_eventloop: rumqttc::EventLoop,

    /// AppId of application on "The Things Network".
    ttn_app_id: String,

    /// Channel receiver by which other parts of the program submit payloads for downlink to
    /// all devices.
    rx_downlink: tokio::sync::mpsc::Receiver<(String, Downlink)>,
}

impl Link {
    /// Size of buffer containing pending MQTT messages.
    const MAX_PENDING_MQTT: usize = 1000;
    /// Size of buffer containing pending uplink messages parsed from MQTT messages.
    const MAX_PENDING_UPLINKS: usize = 1000;

    //####################
    //# - Creation
    //####################
    /// Initialize a new link to "The Things Network".
    pub async fn new(
        ttn_app_id: String,
        mqtt_options: rumqttc::MqttOptions,
    ) -> Result<(Self, tokio::sync::mpsc::Sender<(String, Downlink)>), rumqttc::ClientError> {
        // Initialize the MQTT client, and an event loop to process incoming messages.
        let (mqtt_client, mqtt_eventloop) =
            rumqttc::AsyncClient::new(mqtt_options, Self::MAX_PENDING_MQTT);

        tracing::info!(?ttn_app_id, "initializing ttn-mqtt link");

        // Ask the MQTT client to listen to all messages, receiving each one exactly once.
        //
        // NOTE: Since our access to MQTT is gated behind our specific AppId, we aren't at risk
        // of getting any traffic unrelated to our deployment.
        mqtt_client
            .subscribe("#", rumqttc::QoS::ExactlyOnce)
            .await?;

        tracing::debug!(?mqtt_client, "subscribed to '#'");

        // Create a downlink channel, so others can send us downlink payloads.
        let (tx_downlink, rx_downlink) = tokio::sync::mpsc::channel(Self::MAX_PENDING_UPLINKS);

        Ok((
            Self {
                ttn_app_id,
                mqtt_client,
                mqtt_eventloop,
                rx_downlink,
            },
            tx_downlink,
        ))
    }

    //####################
    //# - Server
    //####################
    /// Listen for MQTT events and/or downlink requests, handling each accordingly.
    ///
    /// # MQTT Events
    /// How exactly MQTT events are handled is left up to the user, via the `async `closure `mqtt_event_handler`.
    ///
    /// # Downlink Events
    /// The user should use the `tx` channel-sender returned by [`Self::new`], to queue messages for
    /// downlink.
    ///
    /// Once the [`Downlink`] object is received over the channel, accompanied by a device ID, a
    /// payload is written out as JSON bytes, then published correctly to the given `dev_id`.
    pub async fn listen<EH>(
        mut self,
        ttn_message_handler: EH,
    ) -> Result<(Result<(), MqttBusError>, Result<(), DownlinkBusError>), tokio::task::JoinError>
    where
        EH: for<'m> AsyncFn(Message<'m>) + Send + Sync + 'static,
        for<'a, 'm> <EH as AsyncFnMut<(Message<'m>,)>>::CallRefFuture<'a>: Send,
    {
        use futures_concurrency::future::TryJoin;
        tracing::info!("listening on TTN link");

        // Encapsulate the async closure in an Arc, for cheap non-mut clone.
        let ttn_message_handler = std::sync::Arc::new(ttn_message_handler);

        // Listen to all MQTT events, including uplinks, joins, etc.
        let mqtt_client_bus = tokio::task::spawn(async move {
            let mut handlers = tokio::task::JoinSet::new();

            tracing::info!("listening on ttn-mqtt client bus");
            loop {
                // Wait for the next MQTT event that we're subscribed to.
                let mqtt_event = self.mqtt_eventloop.poll().await?;

                // Log the raw MQTT event.
                tracing::debug!(?mqtt_event);

                // Filter down to incoming Publish events.
                if let rumqttc::Event::Incoming(rumqttc::Packet::Publish(publish_msg)) = mqtt_event
                {
                    // Clone the TTN message handler for use in a spawn, which
                    // requires moving an owned closure in.
                    let ttn_message_handler = ttn_message_handler.clone();

                    // Spawn a handler into the JoinSet.
                    //
                    // NOTE: The loop itself can continue immediately, since the
                    // JoinSet's `.spawn()` guarantees that the closure starts
                    // running immediately.
                    handlers.spawn(async move {
                        // Parse the message, and handle it w/the user closure if it 
                        if let Ok(ttn_message) = Message::parse_publish_msg(&publish_msg)
                            .inspect_err(|err| {
                                tracing::error!(?err, "unable to parse TTN message from MQTT Incoming/Publish payload bytes")
                            }) {
                            tracing::info!(?ttn_message, "handling TTN message");

                            // Handle the message w/user closure.
                            (*ttn_message_handler)(ttn_message).await;
                        }
                    });
                }
            }
        });

        // Listen to downlink requests, handling each as it arrives.
        let rx_downlink_bus = tokio::task::spawn(async move {
            tracing::info!("listening on ttn-mqtt downlink bus");
            loop {
                // Get downlink data, then serialize to convert to bytes.
                let (dev_id, payload) = self
                    .rx_downlink
                    .recv()
                    .await
                    .ok_or(DownlinkBusError::DownlinkChannelClosed)?;

                // Publish downlink to the requested device.
                let payload_bytes = serde_json::to_vec(&payload)?;
                let app_id = &self.ttn_app_id;

                tracing::info!(?app_id, ?dev_id, ?payload, "sending downlink");

                self.mqtt_client.try_publish(
                    std::format!("{app_id}/devices/{dev_id}/down/push"),
                    rumqttc::QoS::ExactlyOnce,
                    false, // Don't retain payload.
                    payload_bytes,
                )?;
            }
        });

        (mqtt_client_bus, rx_downlink_bus).try_join().await
    }
}

/// Error encountered while listening for MQTT events.
#[derive(Debug, thiserror::Error)]
pub enum MqttBusError {
    #[error(transparent)]
    ConnectionError(#[from] rumqttc::ConnectionError),
}

/// Error encountered while handling downlink requests.
#[derive(Debug, thiserror::Error)]
pub enum DownlinkBusError {
    #[error("unable to retrieve downlink request from downlink channel, since it has been closed")]
    DownlinkChannelClosed,

    #[error("unable to serialize downlink payload to JSON bytes")]
    DownlinkToBytesError(#[from] serde_json::Error),

    #[error("unable to publish downlink to MQTT channel")]
    PublishError(#[from] rumqttc::ClientError),
}

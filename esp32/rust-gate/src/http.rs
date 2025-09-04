use std::{sync::mpsc, time::Duration};

use anyhow::Context;
use bumpalo::{vec, Bump};
use embedded_svc::http::client::Client as HttpClient;
use esp_idf_svc::ws::client::{
    EspWebSocketClient, EspWebSocketClientConfig, FrameType, WebSocketEvent, WebSocketEventType,
};
use esp_idf_svc::{
    http::{
        client::{Configuration as HttpConfiguration, EspHttpConnection, Response},
        Method,
    },
    sys::esp_crt_bundle_attach,
    tls::X509,
};

use crate::config::{config, WS_URI};
use crate::ota::check_for_updates;

pub mod status {
    pub const OK: u16 = 200;
    pub const NOT_MODIFIED: u16 = 304;
}

pub struct ApiRequest<'a> {
    alloc: Bump,
    client: &'a mut HttpClient<EspHttpConnection>,
}

impl<'a> ApiRequest<'a> {
    pub fn new(client: &'a mut HttpClient<EspHttpConnection>) -> Self {
        Self {
            client,
            alloc: Bump::new(),
        }
    }

    pub fn request(
        &'a mut self,
        method: Method,
        path: &str,
        additional_headers: &'a [(&str, &str)],
    ) -> anyhow::Result<Response<&'a mut EspHttpConnection>> {
        let uri = self.alloc.alloc_with(|| config.api.base_url.clone() + path);
        let headers = self
            .alloc
            .alloc(vec![in &self.alloc; ("Authorization", config.api.api_key.as_str())]);
        headers.extend_from_slice_copy(&additional_headers);

        let request = self
            .client
            .request(method, uri, headers)
            .context("api request failed")?;
        let response = request.submit()?;
        return Ok(response);
    }

    pub fn verify(&'a mut self) -> anyhow::Result<()> {
        let response = self.request(Method::Get, "/gate/verify", &[])?;
        anyhow::ensure!(response.status() == 200, "api unreachable");
        Ok(())
    }
}

pub fn new_http_client() -> anyhow::Result<HttpClient<EspHttpConnection>> {
    let conf = &HttpConfiguration {
        crt_bundle_attach: Some(esp_crt_bundle_attach),
        timeout: config.api.timeout,
        ..Default::default()
    };
    let conn = EspHttpConnection::new(conf).context("failed to create http connection")?;
    return Ok(HttpClient::wrap(conn));
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ApiEvent {
    Connected,
    Closed,
    MessageReceived,
}

struct ApiConnection<'a> {
    client: Option<WSClient<'a>>,
    tx: mpsc::Sender<ApiEvent>,
    pub rx: mpsc::Receiver<ApiEvent>,
}

struct WSClient<'a> {
    config: EspWebSocketClientConfig<'a>,
    client: EspWebSocketClient<'a>,
}

impl<'a> ApiConnection<'a> {
    fn handle_ws_event(&mut self, event: &WebSocketEvent) -> anyhow::Result<()> {
        match event.event_type {
            WebSocketEventType::Pong | WebSocketEventType::BeforeConnect => (),
            WebSocketEventType::Connected => {
                log::info!("API connection connected");
                self.tx.send(ApiEvent::Connected)?;
            }
            WebSocketEventType::Disconnected => {
                log::info!("API connection disconnected");
            }
            WebSocketEventType::Close(reason) => {
                log::info!("API connection close with {reason:?}");
            }
            WebSocketEventType::Closed => {
                log::info!("API connection closed");
            }
            WebSocketEventType::Text(data) => {
                log::info!("API connection message: {data}");
            }
            WebSocketEventType::Binary(data) => {
                log::info!("API connection binary message: {data:?}")
            }
            WebSocketEventType::Ping => self.send(FrameType::Pong, &[])?,
        }

        Ok(())
    }

    pub fn send(&mut self, frame_type: FrameType, data: &[u8]) -> anyhow::Result<()> {
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("API connection is gone"))?;

        anyhow::ensure!(
            client.is_connected(),
            "API connection is nolonger connected"
        );

        client
            .send(frame_type, data)
            .context("failed to send message")
    }

    fn reconnect(&mut self) -> anyhow::Result<()> {
        if let Some(client) = self.client.take() {
            drop(client);
        }

        // let mut client = Some(EspWebSocketClient::new(
        //     &WS_URI,
        //     &self.config,
        //     config.api.timeout.unwrap_or(Duration::from_secs(60)),
        //     |event| match event {
        //         Err(err) => log::error!("API connection error: {}", err),
        //         Ok(event) => self
        //             .handle_ws_event(event)
        //             .unwrap_or_else(|err| log::error!("error while handling API event: {}", err)),
        //     },
        // )?);

        Ok(())
    }
}

fn reconnect<'a>(connection: &mut ApiConnection<'a>) -> anyhow::Result<()> {
    let ws_config = EspWebSocketClientConfig {
        server_cert: Some(X509::pem_until_nul(
            include_str!("../lets_encrypt.pem").as_bytes(),
        )),
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel::<WebSocketEvent>();

    let client = EspWebSocketClient::<'a>::new(
        &WS_URI,
        &ws_config,
        config.api.timeout.unwrap_or(Duration::from_secs(60)),
        move |event| match event {
            Err(err) => log::error!("API connection error: {}", err),
            Ok(event) => tx
                .send(*event.clone())
                .unwrap_or_else(|err| log::error!("failed to prepare event for handling: {err}")),
        },
    )?;

    connection.client = Some(WSClient {
        client,
        config: ws_config,
    });
    Ok(())
}

pub fn new_api_websocket<'a>() -> anyhow::Result<ApiConnection<'a>> {
    let (tx, rx) = mpsc::channel::<ApiEvent>();
    let mut connection = ApiConnection {
        config: EspWebSocketClientConfig {
            server_cert: Some(X509::pem_until_nul(
                include_str!("../lets_encrypt.pem").as_bytes(),
            )),
            ..Default::default()
        },
        rx,
        tx,
        client: None,
    };

    connection.reconnect()?;

    return Ok(connection);
}

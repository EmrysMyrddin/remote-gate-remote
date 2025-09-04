use anyhow::Context;
use esp_idf_svc::wifi::{self, BlockingWifi, EspWifi};

use crate::config::config;

pub fn connect_wifi(wifi: &mut BlockingWifi<EspWifi>) -> anyhow::Result<()> {
    log::info!("Starting Wifi");
    wifi.start().context("failed to start wifi driver")?;

    log::info!("Scanning available wifis");
    let available_wifis = wifi.scan().context("failed to scan nearby WiFis")?;
    for w in available_wifis.iter() {
        log::info!(
            "\t- {} ({:?}) : {}",
            w.ssid,
            w.auth_method
                .map(|a| format!("{a:?}"))
                .unwrap_or(String::from("Unprotected")),
            w.signal_strength
        );
    }

    let conf = config.wifi.networks
        .iter()
        .filter(|conf| available_wifis.iter().any(|w| conf.ssid == w.ssid))
        .next()
        .with_context(|| format!("No known wifi in range"))?;

    log::info!("Connecting to {}", conf.ssid);

    wifi.set_configuration(&wifi::Configuration::Client(conf.clone()))
        .context("configuration of WiFi")?;
    wifi.connect()
        .context("failed to connect to selected WiFi")?;
    wifi.wait_netif_up()
        .context("failed to setup network interface")?;

    let ip_info = wifi
        .wifi()
        .sta_netif()
        .get_ip_info()
        .context("failed to get ip info")?;
    log::info!(
        "Connected: {} (gateway {})",
        ip_info.ip,
        ip_info.subnet.gateway
    );

    Ok(())
}

use anyhow::Context;
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::prelude::Peripherals,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, EspWifi},
};
use http::{new_http_client, ApiRequest};
use ota::{check_for_updates, update_failed, update_success};
use setup::setup;
use wifi::connect_wifi;

mod config;
mod http;
mod ota;
mod setup;
mod wifi;

fn main() -> anyhow::Result<()> {
    setup().context("Setup failed")?;

    let peripherals = Peripherals::take()?;
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, sys_loop.clone(), Some(nvs))?,
        sys_loop,
    )?;

    connect_wifi(&mut wifi)?;

    let mut http_client = new_http_client()?;

    check_for_updates(&mut http_client)?;

    match ApiRequest::new(&mut http_client).verify() {
        Ok(()) => {
            log::info!("The API is reachable");
            update_success()
                .unwrap_or_else(|err| log::error!("failed to mark update as valid: {err}"));
        }
        Err(err) => {
            log::error!("{}", err);
            update_failed().expect("failed to mark failed update");
        }
    }

    Ok(())
}

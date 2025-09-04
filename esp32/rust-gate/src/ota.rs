#![allow(unexpected_cfgs)]

use crate::http::{self, ApiRequest};
use anyhow::{anyhow, bail, Context};
use embedded_svc::http::client::Client as HttpClient;
use esp_idf_svc::{
    http::{
        client::{EspHttpConnection, Response},
        Method::Get,
    },
    io,
    ota::{EspFirmwareInfoLoad, EspOta, EspOtaUpdate, FirmwareInfo, SlotState},
    sys::esp_app_desc,
};

esp_app_desc!();

pub fn check_for_updates(client: &mut HttpClient<EspHttpConnection>) -> anyhow::Result<()> {
    let mut ota = EspOta::new().context("failed to obtain OTA instance")?;

    let current_version = get_running_version(&ota)?;
    log::info!("Current version: {current_version}");

    log::info!("Checking for updates...");

    let mut request = ApiRequest::new(client);
    let headers = [
        ("Accept", "application/octet-stream"),
        ("X-Esp32-Version", &current_version),
    ];
    let response = request.request(Get, "/gate/firmware", &headers)?;

    if response.status() == http::status::NOT_MODIFIED {
        log::info!("Already up to date");
    } else if response.status() == http::status::OK {
        log::info!("An update is available, updating...");
        let mut update = ota.initiate_update().context("failed to initiate update")?;

        match download_update(response, &mut update).context("failed to download update") {
            Ok(_) => {
                log::info!("Update done. Restarting...");
                update.complete().context("failed to complete update")?;
                esp_idf_svc::hal::reset::restart();
            }
            Err(err) => {
                log::error!("Update failed: {err}");
                update.abort().context("failed to abort update")?;
            }
        };
    }

    Ok(())
}

fn download_update(
    mut response: Response<&mut EspHttpConnection>,
    update: &mut EspOtaUpdate<'_>,
) -> anyhow::Result<()> {
    let mut buffer = [0 as u8; 1024];

    let update_info = read_firmware_info(&mut buffer, &mut response, update)?;
    log::info!("Update version: {}", update_info.version);

    io::utils::copy(response, update, &mut buffer)?;

    Ok(())
}

fn read_firmware_info(
    buffer: &mut [u8],
    response: &mut Response<&mut EspHttpConnection>,
    update: &mut EspOtaUpdate,
) -> anyhow::Result<FirmwareInfo> {
    let update_info_load = EspFirmwareInfoLoad {};
    let mut update_info = FirmwareInfo {
        version: Default::default(),
        released: Default::default(),
        description: Default::default(),
        signature: Default::default(),
        download_id: Default::default(),
    };

    loop {
        let n = response.read(buffer)?;
        update.write(&buffer[0..n])?;
        if update_info_load.fetch(&buffer[0..n], &mut update_info)? {
            return Ok(update_info);
        }
    }
}

fn get_running_version(ota: &EspOta) -> anyhow::Result<heapless::String<24>> {
    Ok(ota
        .get_running_slot()?
        .firmware
        .ok_or(anyhow!("missing firmware info for running slot"))?
        .version)
}

pub fn update_success() -> anyhow::Result<()> {
    let mut ota = EspOta::new().context("failed to obtain OTA instance")?;
    let running_slot = ota
        .get_running_slot()
        .context("failed to get running slot")?;

    if running_slot.state == SlotState::Factory {
        log::info!("Running slot is the factory reset, can't mark it");
        return Ok(());
    }

    if running_slot.state != SlotState::Valid {
        ota.mark_running_slot_valid()
            .context("failed to mark running slot as Valid")?;
        log::info!("The running firmware has been marked as valid");
    }

    return Ok(());
}

pub fn update_failed() -> anyhow::Result<()> {
    let mut ota = EspOta::new().context("failed to obtain OTA instance")?;
    let running_slot = ota
        .get_running_slot()
        .context("failed to get running slot")?;

    if running_slot.state == SlotState::Factory {
        bail!("factory slot can't be marked");
    }

    Err(ota.mark_running_slot_invalid_and_reboot()).context("failed to rollback")
}

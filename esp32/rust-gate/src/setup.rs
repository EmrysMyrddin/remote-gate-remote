pub fn setup() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    esp_idf_svc::log::set_target_level("*", log::LevelFilter::Warn)?;
    esp_idf_svc::log::set_target_level("rust_gate::wifi", log::LevelFilter::Info)?;
    esp_idf_svc::log::set_target_level("rust_gate::setup", log::LevelFilter::Info)?;
    esp_idf_svc::log::set_target_level("rust_gate::config", log::LevelFilter::Info)?;
    esp_idf_svc::log::set_target_level("rust_gate::ota", log::LevelFilter::Info)?;
    esp_idf_svc::log::set_target_level("rust_gate::http", log::LevelFilter::Info)?;
    esp_idf_svc::log::set_target_level("rust_gate", log::LevelFilter::Debug)?;

    log::info!(
        "

          #==========================#
          #           START          #
          #==========================#
      "
    );

    Ok(())
}

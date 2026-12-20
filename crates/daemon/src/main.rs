use tracing::info;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    info!("peripherals-daemon stub initialized (D-Bus service planned for Phase 4)");
    Ok(())
}

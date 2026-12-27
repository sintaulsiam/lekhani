//! Lekhani IBus Daemon Main Entrypoint

#[cfg(unix)]
mod engine;

#[cfg(unix)]
use engine::LekhaniIBusEngine;
#[cfg(unix)]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use tracing::{info, warn};
#[cfg(unix)]
use zbus::connection::Builder;
#[cfg(unix)]
use zbus::interface;
#[cfg(unix)]
use zbus::zvariant::OwnedObjectPath;

#[cfg(unix)]
const IBUS_BUS_NAME: &str = "org.freedesktop.IBus.Lekhani";
#[cfg(unix)]
const IBUS_FACTORY_PATH: &str = "/org/freedesktop/IBus/Factory";

#[cfg(unix)]
struct LekhaniIBusFactory {
    next_id: Arc<AtomicUsize>,
}

#[cfg(unix)]
#[interface(name = "org.freedesktop.IBus.Factory")]
impl LekhaniIBusFactory {
    async fn create_engine(
        &mut self,
        #[zbus(object_server)] server: &zbus::ObjectServer,
        engine_name: &str,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let path_str = format!("/org/freedesktop/IBus/Engine/lekhani_{id}");
        let path = OwnedObjectPath::try_from(path_str.as_str()).map_err(|e| {
            zbus::fdo::Error::Failed(format!("invalid engine object path '{path_str}': {e}"))
        })?;

        info!(engine_name, path = %path_str, "Creating Lekhani IBus engine instance");
        let engine = LekhaniIBusEngine::new_for_engine(engine_name);
        let service = engine.service();
        server
            .at(&path, engine)
            .await
            .map_err(|e| zbus::fdo::Error::Failed(format!("failed to export engine: {e}")))?;
        server
            .at(&path, service)
            .await
            .map_err(|e| zbus::fdo::Error::Failed(format!("failed to export service: {e}")))?;

        Ok(path)
    }
}

#[cfg(unix)]
fn parse_ibus_bus_file(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(addr) = trimmed.strip_prefix("IBUS_ADDRESS=") {
            let addr = addr.trim();
            if !addr.is_empty() {
                return Some(addr.to_string());
            }
        }
    }
    None
}

#[cfg(unix)]
fn resolve_ibus_address() -> Option<String> {
    if let Ok(addr) = std::env::var("IBUS_ADDRESS") {
        let trimmed = addr.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    if let Ok(output) = std::process::Command::new("ibus").arg("address").output() {
        if output.status.success() {
            let addr = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !addr.is_empty() {
                return Some(addr);
            }
        }
    }

    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    let bus_dir = config_home.join("ibus").join("bus");
    let entries = std::fs::read_dir(bus_dir).ok()?;
    let mut files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if meta.is_file() {
                Some((meta.modified().ok(), e.path()))
            } else {
                None
            }
        })
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, path) in files {
        if let Ok(content) = std::fs::read_to_string(path) {
            if let Some(addr) = parse_ibus_bus_file(&content) {
                return Some(addr);
            }
        }
    }

    None
}

#[cfg(unix)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let launched_by_ibus = std::env::args().any(|arg| arg == "--ibus");
    info!(
        launched_by_ibus,
        "Starting Lekhani IBus Input Method Engine..."
    );

    let factory = LekhaniIBusFactory {
        next_id: Arc::new(AtomicUsize::new(1)),
    };

    let ibus_addr = resolve_ibus_address();
    let builder = match ibus_addr.as_deref() {
        Some(addr) => {
            info!(address = %addr, "Connecting to private IBus D-Bus address");
            Builder::address(addr)?
        }
        None => {
            warn!("No IBus D-Bus address found; falling back to session bus");
            Builder::session()?
        }
    };

    let _conn = builder
        .name(IBUS_BUS_NAME)?
        .serve_at(IBUS_FACTORY_PATH, factory)?
        .build()
        .await?;

    if launched_by_ibus {
        info!(
            bus_name = IBUS_BUS_NAME,
            factory_path = IBUS_FACTORY_PATH,
            "Lekhani IBus factory registered (--ibus mode)"
        );
    } else {
        info!(
            bus_name = IBUS_BUS_NAME,
            factory_path = IBUS_FACTORY_PATH,
            "Lekhani IBus factory registered (standalone mode; pass --ibus when launched by ibus-daemon)"
        );
    }

    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        res = tokio::signal::ctrl_c() => { res?; }
        _ = sigterm.recv() => {}
    }
    info!("Shutting down Lekhani IBus engine...");

    Ok(())
}

#[cfg(not(unix))]
fn main() {
    eprintln!("Lekhani IBus engine daemon is only supported on Linux/Unix platforms.");
}

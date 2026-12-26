//! Windows service integration.
use crate::{serve, state::Config};
use anyhow::Context;
use std::{ffi::OsString, process::Command, sync::OnceLock, time::Duration};
use windows_service::{
    define_windows_service,
    service::{
        ServiceAccess, ServiceControl, ServiceControlAccept, ServiceErrorControl, ServiceExitCode,
        ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
    },
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
    service_manager::{ServiceManager, ServiceManagerAccess},
};

const NAME: &str = "FreeMDM";
static CONFIG: OnceLock<Config> = OnceLock::new();

define_windows_service!(ffi_main, service_main);

/// Entry point used by the service control manager.
pub fn run(config: Config) -> anyhow::Result<()> {
    std::fs::create_dir_all(&config.data)?;
    let path = config.data.join("freemdm.log");
    if path.metadata().is_ok_and(|m| m.len() > 10 * 1024 * 1024) {
        let _ = std::fs::rename(&path, config.data.join("freemdm.old.log"));
    }
    let log = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    tracing_subscriber::fmt().with_target(false).with_ansi(false).with_writer(log).init();
    let _ = CONFIG.set(config);
    service_dispatcher::start(NAME, ffi_main)
        .context("this command is started by Windows; use `freemdm run` in a console")
}

fn service_main(_: Vec<OsString>) {
    if let Err(e) = run_service() {
        tracing::error!("{e:#}");
    }
}

fn run_service() -> anyhow::Result<()> {
    let (tx, rx) = tokio::sync::watch::channel(false);
    let handle = service_control_handler::register(NAME, move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = tx.send(true);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    let status = |state, accept, code| ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: accept,
        exit_code: ServiceExitCode::Win32(code),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    };
    handle.set_service_status(status(
        ServiceState::Running,
        ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
        0,
    ))?;
    let config = CONFIG.get().context("no configuration")?.clone();
    let mut rx = rx;
    let result = serve(config, async move {
        let _ = rx.wait_for(|stop| *stop).await;
    });
    handle.set_service_status(status(
        ServiceState::Stopped,
        ServiceControlAccept::empty(),
        result.is_err() as u32,
    ))?;
    result
}

pub fn install(config: &Config) -> anyhow::Result<()> {
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )
    .context("cannot open the service manager; run as administrator")?;
    let data = std::path::absolute(&config.data)?;
    // The data directory holds the database and the first password: administrators and the
    // service only.
    // The permissions of a directory that already existed are left alone.
    if !data.exists() {
        std::fs::create_dir_all(&data)?;
        run_tool(Command::new("icacls").arg(&data).args([
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
            "*S-1-5-18:(OI)(CI)F",
        ]))?;
    }
    run_tool(Command::new("icacls").arg(&data).args(["/grant", "*S-1-5-19:(OI)(CI)M"]))?;
    let mut args: Vec<OsString> = vec!["service".into(), "run".into()];
    args.extend(["--port".into(), config.port.to_string().into()]);
    args.extend(["--data".into(), data.clone().into_os_string()]);
    if let Some(u) = &config.public_url {
        args.extend(["--public-url".into(), u.into()]);
    }
    let exe = std::env::current_exe()?;
    let service = manager
        .create_service(
            &ServiceInfo {
                name: NAME.into(),
                display_name: "FreeMDM".into(),
                service_type: ServiceType::OWN_PROCESS,
                start_type: ServiceStartType::AutoStart,
                error_control: ServiceErrorControl::Normal,
                executable_path: exe.clone(),
                launch_arguments: args,
                dependencies: vec![],
                // Few rights: the service accepts files from the network.
                account_name: Some("NT AUTHORITY\\LocalService".into()),
                account_password: None,
            },
            ServiceAccess::CHANGE_CONFIG | ServiceAccess::START,
        )
        .context("cannot create the service; run as administrator")?;
    service.set_description("Self-hosted APK distribution server for Android devices")?;
    let rule = format!("localport={}", config.port);
    if let Err(e) = run_tool(Command::new("netsh").args([
        "advfirewall", "firewall", "add", "rule", "name=FreeMDM", "dir=in", "action=allow",
        "protocol=TCP", &rule,
    ])) {
        eprintln!("Could not add the firewall rule: {e}");
    }
    service.start::<OsString>(&[])?;
    println!("FreeMDM is running at http://localhost:{}", config.port);
    println!("Data directory: {}", data.display());
    println!("Initial password: {}", data.join("initial-password.txt").display());
    println!("The service runs {} - do not move this file.", exe.display());
    Ok(())
}

pub fn uninstall() -> anyhow::Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = manager
        .open_service(
            NAME,
            ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS,
        )
        .context("cannot open the service; is it installed, and are you administrator?")?;
    if service.query_status()?.current_state != ServiceState::Stopped {
        service.stop()?;
    }
    service.delete()?;
    let _ = run_tool(
        Command::new("netsh").args(["advfirewall", "firewall", "delete", "rule", "name=FreeMDM"]),
    );
    println!("The service was removed. The data directory was kept.");
    Ok(())
}

fn run_tool(cmd: &mut Command) -> anyhow::Result<()> {
    let out = cmd.output()?;
    anyhow::ensure!(
        out.status.success(),
        "{:?} failed: {}",
        cmd.get_program(),
        String::from_utf8_lossy(&out.stdout).trim()
    );
    Ok(())
}

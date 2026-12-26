mod admin;
mod apk;
mod db;
mod device;
mod error;
#[cfg(windows)]
mod service;
mod state;
#[cfg(test)]
mod tests;
mod web;

use anyhow::{Context, bail};
use state::{App, Config};
use std::{future::Future, path::PathBuf, time::Duration};

const HELP: &str = "\
FreeMDM server - self-hosted APK distribution for Android devices

USAGE:
  freemdm [run]                 Run in the foreground
  freemdm set-password          Read a new admin password from standard input
  freemdm healthcheck           Exit 0 if the local server answers
  freemdm service install       Install and start the Windows service (as administrator)
  freemdm service uninstall     Stop and remove the Windows service (data is kept)

OPTIONS (environment variable in brackets):
  --port <PORT>                 Port to listen on, default 8080 [FREEMDM_PORT]
  --data <DIR>                  Data directory, default ./data [FREEMDM_DATA]
  --public-url <URL>            Address devices use to reach the server [FREEMDM_PUBLIC_URL]

The first admin password comes from FREEMDM_ADMIN_PASSWORD. If it is not set, a random
one is generated and written to <data>/initial-password.txt.";

fn main() -> anyhow::Result<()> {
    let mut words = Vec::new();
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut port = env("FREEMDM_PORT");
    let mut data = env("FREEMDM_DATA");
    let mut public_url = env("FREEMDM_PUBLIC_URL");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--port" => port = Some(value()?),
            "--data" => data = Some(value()?),
            "--public-url" => public_url = Some(value()?),
            "-h" | "--help" | "help" => {
                println!("{HELP}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("freemdm {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            a if a.starts_with('-') => bail!("unknown option {a}\n\n{HELP}"),
            _ => words.push(arg),
        }
    }
    let data_given = data.is_some();
    let mut config = Config {
        port: port.as_deref().unwrap_or("8080").parse().context("invalid port")?,
        data: PathBuf::from(data.unwrap_or_else(|| "data".into())),
        public_url: public_url.map(|u| state::normalize_url(&u)).transpose()?,
    };
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if words.first() == Some(&"service") && !data_given {
        config.data = PathBuf::from(env("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into()))
            .join("FreeMDM");
    }
    match words.as_slice() {
        [] | ["run"] => {
            tracing_subscriber::fmt().with_target(false).init();
            serve(config, async {
                shutdown_signal().await;
            })
        }
        ["set-password"] => {
            eprintln!("New admin password:");
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            let app = App::open(config)?;
            app.set_password(line.trim_end_matches(['\r', '\n']))?;
            eprintln!("Password changed.");
            Ok(())
        }
        ["healthcheck"] => healthcheck(config.port),
        #[cfg(windows)]
        ["service", "install"] => service::install(&config),
        #[cfg(windows)]
        ["service", "uninstall"] => service::uninstall(),
        #[cfg(windows)]
        ["service", "run"] => service::run(config),
        _ => bail!("unknown command\n\n{HELP}"),
    }
}

/// Runs the server until `stop` resolves.
fn serve(config: Config, stop: impl Future<Output = ()> + Send + 'static) -> anyhow::Result<()> {
    let port = config.port;
    let app = App::open(config)?;
    app.ensure_password()?;
    tokio::runtime::Runtime::new()?.block_on(async move {
        let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
            .await
            .with_context(|| format!("cannot listen on port {port}"))?;
        tracing::info!("FreeMDM listening on http://localhost:{port}");
        let server = axum::serve(listener, web::router(app));
        // Devices keep long polls open, so connections are dropped instead of drained.
        tokio::select! {
            r = server => r?,
            _ = stop => tracing::info!("stopping"),
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        Ok(())
    })
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).expect("signal handler");
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

fn healthcheck(port: u16) -> anyhow::Result<()> {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port))?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut answer = String::new();
    s.read_to_string(&mut answer)?;
    if !answer.contains(" 200 ") {
        bail!("unhealthy");
    }
    Ok(())
}

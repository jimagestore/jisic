use std::net::{Ipv4Addr, SocketAddr};

use anyhow::{Context, Result};
use jisic::auth::Auth;
use jisic::config::{Config, USAGE};
use jisic::state::AppState;
use jisic::{api, apps, db, jobs, store, web};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let config = Config::parse(args)?;
    // For tests only. Variables that are already set win.
    let _ = dotenvy::dotenv();
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let db = db::open(&config.db_path).await?;
    let auth = Auth::init(&db).await?;
    let (state, start) = AppState::new(db, config, auth)?;
    apps::load(&state).await?;
    state.secrets.load(&state.db).await?;
    store::load_all(&state).await?;
    if let Some(folder) = state.config.seed.clone() {
        apps::seed(&state, &folder).await?;
    }

    // Only this machine: a tunnel makes the server reachable from outside.
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, state.config.port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("Cannot listen on {address}"))?;
    tracing::info!("Jisic is running on http://localhost:{}", address.port());

    tokio::spawn(jobs::run(state.clone(), start));
    tokio::spawn(jobs::crawl_app_store::run(state.clone()));
    let stopping = state.stopping.clone();
    let app = api::router(state)
        .fallback(web::fallback)
        .layer(axum::middleware::map_response(web::security_headers));
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        // Progress streams never end by themselves and would hold up the exit.
        stopping.send_replace(true);
    })
    .await?;
    Ok(())
}

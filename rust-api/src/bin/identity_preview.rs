use std::{
    env,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};
use webtopup_rust_api::{
    browser_identity::{router, BrowserIdentity},
    identity_fixture::Fixture,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Deliberately no dotenv or production configuration fallback.
    let admin = env::var("IDENTITY_FIXTURE_ADMIN_URL")?;
    let redis = env::var("IDENTITY_FIXTURE_REDIS_URL")?;
    let origin =
        env::var("IDENTITY_PREVIEW_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:19011".into());
    let fixture = Fixture::create(&admin, &redis).await?;
    let report_path = env::var("IDENTITY_FIXTURE_REPORT").ok();
    let result = run(&fixture, origin, report_path.as_deref()).await;
    let cleanup = fixture.cleanup().await;
    let report_cleanup = if let Some(path) = report_path {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    } else {
        Ok(())
    };
    match (result, cleanup, report_cleanup) {
        (Err(error), _, _) => Err(error),
        (Ok(()), Err(error), _) => Err(error),
        (Ok(()), Ok(()), Err(error)) => Err(error),
        (Ok(()), Ok(()), Ok(())) => Ok(()),
    }
}
async fn run(fixture: &Fixture, origin: String, report_path: Option<&str>) -> anyhow::Result<()> {
    let state = BrowserIdentity::new(
        fixture.app_state(),
        fixture.redis_url.clone(),
        fixture.redis_namespace.clone(),
        origin,
    )
    .await?;
    if let Some(path) = report_path {
        use std::{fs::OpenOptions, io::Write, os::unix::fs::OpenOptionsExt};
        // Contains synthetic credentials only. create_new avoids clobbering existing files/symlinks.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        let accounts = serde_json::json!({"normal":{"email":fixture.normal.email,"password":fixture.normal.password},"disabled":{"email":fixture.disabled.email,"password":fixture.disabled.password},"staff":{"email":fixture.staff.email,"password":fixture.staff.password},"otp":{"email":fixture.otp.email,"password":fixture.otp.password},"full_slots":{"email":fixture.full_slots.email,"password":fixture.full_slots.password},"otpSeed":fixture.otp_seed,"database":fixture.database_name});
        file.write_all(serde_json::to_string(&accounts)?.as_bytes())?;
    }
    webtopup_rust_api::sql_auth::warm_login_timing_material();
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 19011);
    let listener = tokio::net::TcpListener::bind(address).await?;
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(unix)]
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    let app = router(state);
    let shutdown = async move {
        #[cfg(unix)]
        tokio::select! { _=term.recv()=>{}, _=interrupt.recv()=>{} }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
    };
    eprintln!("Isolated identity preview listening on http://{address}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await?;
    Ok(())
}
#[cfg(unix)]
async fn shutdown() {
    use tokio::signal::unix::{signal, SignalKind};
    let mut term = signal(SignalKind::terminate()).expect("SIGTERM handler");
    tokio::select! {_ = tokio::signal::ctrl_c()=>{},_ = term.recv()=>{}}
}
#[cfg(not(unix))]
async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
}

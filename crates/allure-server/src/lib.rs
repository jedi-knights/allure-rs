use axum::Router;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use tower_http::services::ServeDir;

/// Build the router that serves the report directory as static files.
///
/// Split out from `serve_report` so it is testable without binding a
/// socket.
pub fn build_router<P: AsRef<Path>>(report_dir: P) -> Router {
    Router::new().nest_service("/", ServeDir::new(report_dir))
}

pub async fn serve_report(
    report_dir: PathBuf,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let app = build_router(report_dir);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("Serving report on http://{addr}");
    axum::Server::bind(&addr)
        .serve(app.into_make_service())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tempfile::TempDir;
    use tower::ServiceExt;

    #[tokio::test]
    async fn build_router_serves_existing_file() {
        let dir = TempDir::new().expect("tmp dir");
        std::fs::write(dir.path().join("index.html"), "hello").expect("write");

        let response = build_router(dir.path())
            .oneshot(
                Request::builder()
                    .uri("/index.html")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("request");

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn build_router_returns_404_for_missing_file() {
        let dir = TempDir::new().expect("tmp dir");

        let response = build_router(dir.path())
            .oneshot(
                Request::builder()
                    .uri("/nope.txt")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("request");

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}

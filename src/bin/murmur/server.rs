use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequest, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use counterfactual::{Result, ballot, field, intake, price_test, study};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{net::TcpListener, sync::Semaphore};

const MAX_REQUEST: usize = 12 * 1024 * 1024;
const CONCURRENT_STUDIES: usize = 4;

#[derive(Clone)]
struct Studio {
    port: u16,
    slots: Arc<Semaphore>,
}

fn error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "error": message.into() }))).into_response()
}

// Validate the authority even for reads. Browsers can resolve arbitrary DNS
// names to loopback. Only the advertised address and localhost are intended.
fn local_authority(headers: &HeaderMap, port: u16) -> bool {
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let allowed = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let bare = port == 80 && matches!(host, "127.0.0.1" | "localhost");
    if !bare && !allowed.iter().any(|a| a.eq_ignore_ascii_case(host)) {
        return false;
    }
    headers.get(header::ORIGIN).is_none_or(|v| {
        v.to_str()
            .is_ok_and(|origin| origin.eq_ignore_ascii_case(&format!("http://{host}")))
    })
}

async fn protect(State(app): State<Studio>, req: Request, next: Next) -> Response {
    let mut response = if local_authority(req.headers(), app.port) {
        next.run(req).await
    } else {
        error(
            StatusCode::FORBIDDEN,
            "Use the local studio address printed in the terminal.",
        )
    };
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
    ));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

// All CPU and inference work uses the same bounded worker pool as ordinary studies.
async fn run_job<T, R>(
    app: Studio,
    request: Request,
    job: impl FnOnce(T) -> Result<R> + Send + 'static,
) -> Response
where
    T: DeserializeOwned + Send + 'static,
    R: IntoResponse + Send + 'static,
{
    let Ok(permit) = app.slots.try_acquire_owned() else {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "Four studies are running. Try again after one finishes.",
        );
    };
    let body = tokio::time::timeout(
        Duration::from_secs(30),
        Json::<T>::from_request(request, &()),
    )
    .await;
    let input = match body {
        Ok(Ok(Json(input))) => input,
        Ok(Err(e)) => return error(e.status(), e.body_text()),
        Err(_) => {
            return error(
                StatusCode::REQUEST_TIMEOUT,
                "The upload exceeded 30 seconds.",
            );
        }
    };
    // Keep the permit attached to the actual worker even if a browser disconnects.
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job(input).map_err(|e| {
            let status = if e.is::<intake::ProviderError>() {
                StatusCode::BAD_GATEWAY
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            };
            (status, e.to_string())
        })
    })
    .await;
    match result {
        Ok(Ok(value)) => value.into_response(),
        Ok(Err((status, message))) => error(status, message),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The study worker stopped unexpectedly.",
        ),
    }
}

async fn new_study(State(app): State<Studio>, request: Request) -> Response {
    run_job(app, request, |input| study::execute(input).map(Json)).await
}

async fn design(State(app): State<Studio>, request: Request) -> Response {
    run_job(app, request, |input: price_test::PriceTest| {
        input.design().map(Json)
    })
    .await
}

async fn questionnaire(State(app): State<Studio>, request: Request) -> Response {
    run_job(app, request, |spec: field::Spec| {
        let html = ballot::render(&spec)?;
        Ok((
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=murmur-questionnaire.html",
                ),
            ],
            html,
        ))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldData {
    design: field::Spec,
    responses: Vec<field::Response>,
}

async fn analyze_field(State(app): State<Studio>, request: Request) -> Response {
    run_job(app, request, |data: FieldData| {
        field::analyze(&data.design, &data.responses).map(Json)
    })
    .await
}

async fn example() -> Response {
    #[derive(serde::Serialize)]
    struct Example {
        #[serde(flatten)]
        report: study::StudyReport,
        example_brief: &'static str,
    }
    match study::example() {
        Ok(report) => Json(Example {
            report,
            example_brief: study::EXAMPLE.trim(),
        })
        .into_response(),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The bundled example could not be loaded.",
        ),
    }
}

fn assets(mime: &'static str, bytes: &'static [u8]) -> axum::routing::MethodRouter<Studio> {
    get(move || async move { ([(header::CONTENT_TYPE, mime)], bytes) })
}

fn router(port: u16) -> Router {
    let state = Studio {
        port,
        slots: Arc::new(Semaphore::new(CONCURRENT_STUDIES)),
    };
    Router::new()
        .route(
            "/",
            assets(
                "text/html; charset=utf-8",
                include_bytes!("../../../web/index.html"),
            ),
        )
        .route(
            "/app.css",
            assets(
                "text/css; charset=utf-8",
                include_bytes!("../../../web/app.css"),
            ),
        )
        .route(
            "/app.js",
            assets(
                "text/javascript; charset=utf-8",
                include_bytes!("../../../web/app.js"),
            ),
        )
        .route(
            "/fonts/dm-sans.woff2",
            assets(
                "font/woff2",
                include_bytes!("../../../web/fonts/dm-sans.woff2"),
            ),
        )
        .route(
            "/fonts/instrument-serif.woff2",
            assets(
                "font/woff2",
                include_bytes!("../../../web/fonts/instrument-serif.woff2"),
            ),
        )
        .route(
            "/fonts/dm-sans.txt",
            assets(
                "text/plain",
                include_bytes!("../../../web/fonts/DM-Sans-LICENSE.txt"),
            ),
        )
        .route(
            "/fonts/instrument-serif.txt",
            assets(
                "text/plain",
                include_bytes!("../../../web/fonts/Instrument-Serif-LICENSE.txt"),
            ),
        )
        .route(
            "/api/status",
            get(|| async { Json(json!({"model":intake::provider_model()})) }),
        )
        .route(
            "/field",
            assets(
                "text/html; charset=utf-8",
                include_bytes!("../../../web/field.html"),
            ),
        )
        .route(
            "/field.js",
            assets(
                "text/javascript; charset=utf-8",
                include_bytes!("../../../web/field.js"),
            ),
        )
        .route(
            "/field.css",
            assets(
                "text/css; charset=utf-8",
                include_bytes!("../../../web/field.css"),
            ),
        )
        .route(
            "/api/field/example",
            assets("application/json", price_test::EXAMPLE.as_bytes()),
        )
        .route("/api/field/design", post(design))
        .route("/api/field/ballot", post(questionnaire))
        .route("/api/field/analyze", post(analyze_field))
        .route("/api/example", get(example))
        .route("/api/studies", post(new_study))
        .fallback(|| async { error(StatusCode::NOT_FOUND, "Unknown route.") })
        .layer(DefaultBodyLimit::max(MAX_REQUEST))
        .layer(middleware::from_fn_with_state(state.clone(), protect))
        .with_state(state)
}

#[tokio::main]
pub async fn serve(port: u16) -> Result<()> {
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await?;
    let addr = listener.local_addr()?;
    eprintln!("Murmur Studio   http://{addr}\nPress Ctrl+C to stop.");
    axum::serve(listener, router(addr.port()))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

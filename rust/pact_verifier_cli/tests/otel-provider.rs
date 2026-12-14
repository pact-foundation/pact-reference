//! Exercises the verifier CLI against an instrumented HTTP provider that returns its server span context.

use std::collections::HashMap;
use std::path::Path;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use insta::assert_snapshot;
use opentelemetry::Context;
use opentelemetry::propagation::TextMapPropagator;
use opentelemetry::trace::{SpanId, SpanKind, TraceContextExt, TraceId, Tracer, TracerProvider};
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{IdGenerator, Sampler, SdkTracer, SdkTracerProvider};
use tokio::net::TcpListener;
use tokio::process::Command;

// Fixed IDs keep the example output reproducible while the SDK creates the span.
#[derive(Debug)]
struct ExampleIds;

impl IdGenerator for ExampleIds {
  fn new_trace_id(&self) -> TraceId {
    TraceId::from(0x0123456789abcdef0123456789abcdef)
  }

  fn new_span_id(&self) -> SpanId {
    SpanId::from(0x0123456789abcdef)
  }
}

async fn get_order(State(tracer): State<SdkTracer>) -> (StatusCode, [(&'static str, String); 1]) {
  let span = tracer
    .span_builder("GET /orders/{id}")
    .with_kind(SpanKind::Server)
    .start(&tracer);
  let context = Context::new().with_span(span);
  let mut headers = HashMap::new();
  TraceContextPropagator::new().inject_context(&context, &mut headers);

  (
    StatusCode::NOT_FOUND,
    [("traceparent", headers.remove("traceparent").unwrap())],
  )
}

#[tokio::test]
async fn reports_provider_traceparent_on_mismatch() {
  let tracer_provider = SdkTracerProvider::builder()
    .with_sampler(Sampler::AlwaysOn)
    .with_id_generator(ExampleIds)
    .build();
  let app = Router::new()
    .route("/orders/42", get(get_order))
    .with_state(tracer_provider.tracer("orders-api"));
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let port = listener.local_addr().unwrap().port().to_string();
  let server = tokio::spawn(async move {
    axum::serve(listener, app).await.unwrap();
  });

  let pact = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pacts/otel-provider.json");
  let output = Command::new(env!("CARGO_BIN_EXE_pact-verifier"))
    .env("PACT_DO_NOT_TRACK", "true")
    .arg("--file")
    .arg(pact)
    .args([
      "--hostname",
      "127.0.0.1",
      "--port",
      &port,
      "--no-colour",
      "--loglevel",
      "error",
      "--request-timeout",
      "5000",
    ])
    .output()
    .await
    .unwrap();
  server.abort();

  assert_eq!(
    output.status.code(),
    Some(1),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let stdout = std::str::from_utf8(&output.stdout).unwrap();
  print!("{stdout}");
  let (_, failures) = stdout
    .split_once("\nFailures:\n")
    .expect("CLI should report verification failures");
  assert_snapshot!(failures);
}

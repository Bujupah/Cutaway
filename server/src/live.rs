//! The public `/live` page: rooms, players and a few figures, without join codes.
use crate::Server;
use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::{Html, IntoResponse, sse::{Event, KeepAlive, Sse}},
};
use futures_util::stream::{self, Stream};
use std::{convert::Infallible, sync::Arc, time::Duration};

const PAGE: &str = include_str!("live.html");

pub(crate) async fn page() -> impl IntoResponse {
    ([(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))], Html(PAGE))
}

pub(crate) async fn snapshot(State(s): State<Arc<Server>>) -> impl IntoResponse {
    let body = serde_json::to_string(&s.live()).unwrap_or_else(|_| "{}".into());
    ([(header::CONTENT_TYPE, HeaderValue::from_static("application/json")), (header::CACHE_CONTROL, HeaderValue::from_static("no-store"))], body)
}

pub(crate) async fn events(State(s): State<Arc<Server>>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = stream::unfold((s, true), |(s, first)| async move {
        if !first { tokio::time::sleep(Duration::from_secs(1)).await; }
        let data = serde_json::to_string(&s.live()).unwrap_or_else(|_| "{}".into());
        Some((Ok(Event::default().data(data)), (s, false)))
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
}

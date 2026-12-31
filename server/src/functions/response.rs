//! Функции для ответов сервера

use axum::{body::Body, http::StatusCode, response::Response};

pub fn inerror_res(text: String) -> Response {
    Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::new(format!("Внутренняя ошибка сервера: {}", text)))
        .unwrap()
}

pub fn bad_request(text: String) -> Response {
    Response::builder()
        .status(StatusCode::BAD_REQUEST)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::new(text))
        .unwrap()
}

pub fn not_found(text: String) -> Response {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::new(text))
        .unwrap()
}

pub fn not_implemented(text: String) -> Response {
    Response::builder()
        .status(StatusCode::NOT_IMPLEMENTED)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::new(text))
        .unwrap()
}

pub fn too_many_requests(text: String) -> Response {
    Response::builder()
        .status(StatusCode::TOO_MANY_REQUESTS)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Body::new(text))
        .unwrap()
}

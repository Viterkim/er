use axum::{
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use er::*;

#[derive(Er)]
pub struct NotFoundErr(pub String);
pub fn lookup(name: &str) -> ErResult<String, NotFoundErr> {
    if name == "HaandboldFuglen" {
        Ok(name.into())
    } else {
        er_bail!(|_| name);
    }
}

#[derive(Er)]
#[er(wrap)]
pub enum HandlerErr {
    NotFound,
    Internal,
}
pub async fn handler(Path(name): Path<String>) -> Result<String, HandlerErrWrap> {
    let value = lookup(&name).er(HandlerErr::not_found)?;
    Ok(value)
}

// Wrap gives us a local type for Axum's trait.
impl IntoResponse for HandlerErrWrap {
    fn into_response(self) -> Response {
        let status = match self.tree.top {
            HandlerErr::NotFound => StatusCode::NOT_FOUND,
            HandlerErr::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };

        (status, self.tree.top.to_string()).into_response()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    pub fn boundary() {
        use std::future::Future;
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};

        let _router: axum::Router =
            axum::Router::new().route("/{name}", axum::routing::get(handler));

        let mut context = Context::from_waker(Waker::noop());
        let Poll::Ready(ok) = pin!(handler(Path("HaandboldFuglen".into()))).poll(&mut context)
        else {
            panic!("handler unexpectedly suspended");
        };
        assert_eq!(ok.into_response().status(), StatusCode::OK);

        let Poll::Ready(missing) = pin!(handler(Path("missing".into()))).poll(&mut context) else {
            panic!("handler unexpectedly suspended");
        };
        assert_eq!(missing.into_response().status(), StatusCode::NOT_FOUND);

        let error = HandlerErr::Internal.er_add(NotFoundErr::new("internal resource"));
        assert_eq!(
            HandlerErrWrap::from(error).into_response().status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}

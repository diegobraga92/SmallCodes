//! The same router in actix-web, so the two frameworks can be compared directly.
//!
//! actix's idioms differ in ways worth naming:
//!
//! * routes are **attributes** (`#[get("/users/{id}")]`) or builder calls, not a
//!   `Router` value you compose and return;
//! * path parameters arrive as a single `web::Path<...>` extractor;
//! * the app factory is a closure (`HttpServer::new(|| App::new()...)`), which is how
//!   actix gives each worker its own instance -- and why shared state has to be
//!   `Arc`ed or registered with `web::Data`.
//!
//! The handlers here are deliberately trivial: the stateful version, and the reason
//! `web::Data<Mutex<...>>` exists, is the follow-up in the README. What matters for
//! the comparison is that both frameworks are tested in-process -- `oneshot` on the
//! axum side, `test::init_service` here.

use actix_web::{App, HttpResponse, HttpServer, Responder, get, post, web};

#[get("/users/{id}")]
async fn get_user(path: web::Path<String>) -> impl Responder {
    let id = path.into_inner();
    HttpResponse::Ok().body(format!("User {id}"))
}

#[post("/users")]
async fn post_user() -> impl Responder {
    HttpResponse::Ok().body("User created")
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    HttpServer::new(|| App::new().service(get_user).service(post_user))
        .bind(("127.0.0.1", 8080))?
        .run()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{http::StatusCode, test};

    /// Builds the same app the server builds, without a socket.
    macro_rules! app {
        () => {
            test::init_service(App::new().service(get_user).service(post_user)).await
        };
    }

    #[actix_web::test]
    async fn get_users_with_an_id_echoes_it() {
        let app = app!();

        let request = test::TestRequest::get().uri("/users/7").to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = test::read_body(response).await;
        assert_eq!(body, "User 7");
    }

    #[actix_web::test]
    async fn post_users_answers_created() {
        let app = app!();

        let request = test::TestRequest::post().uri("/users").to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(test::read_body(response).await, "User created");
    }

    #[actix_web::test]
    async fn an_unregistered_path_is_a_404() {
        // The route exists only with an `{id}` segment: `/users` is *not* matched by
        // `#[get("/users/{id}")]`, which is exactly the routing decision the item is
        // about, so it is asserted rather than assumed.
        let app = app!();

        let request = test::TestRequest::get().uri("/users").to_request();
        let response = test::call_service(&app, request).await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}

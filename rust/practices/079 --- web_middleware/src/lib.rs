//! Request middleware as composable layers with ordering and short-circuiting.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub path: String,
    pub token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

pub type Handler = Box<dyn Fn(Request) -> Response>;
pub type Layer = Box<dyn Fn(&Request, &dyn Fn(Request) -> Response) -> Response>;

pub fn run(layers: &[Layer], request: Request, terminal: &dyn Fn(Request) -> Response) -> Response {
    match layers.split_first() {
        None => terminal(request),
        Some((first, rest)) => first(&request, &|next| run(rest, next, terminal)),
    }
}

pub fn auth_layer(token: &'static str) -> Layer {
    Box::new(move |request, next| {
        if request.token.as_deref() == Some(token) {
            next(request.clone())
        } else {
            Response { status: 401, body: "unauthorized".into() }
        }
    })
}

pub fn header_layer(name: &'static str) -> Layer {
    Box::new(move |request, next| {
        let mut response = next(request.clone());
        response.body = format!("{name}: {}", response.body);
        response
    })
}

pub fn terminal() -> Handler {
    Box::new(|request| Response { status: 200, body: format!("ok {}", request.path) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(token: Option<&str>) -> Request {
        Request { path: "/items".into(), token: token.map(str::to_owned) }
    }

    #[test]
    fn layers_run_in_order() {
        let layers = vec![header_layer("outer"), header_layer("inner")];
        let response = run(&layers, request(Some("secret")), &terminal());
        assert_eq!(response.body, "outer: inner: ok /items");
    }

    #[test]
    fn auth_short_circuits() {
        let layers = vec![header_layer("outer"), auth_layer("secret")];
        let response = run(&layers, request(None), &terminal());
        assert_eq!(response.status, 401);
        assert_eq!(response.body, "outer: unauthorized");
    }
}

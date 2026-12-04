use http::{Extensions, Method, StatusCode};
use reqwest::{Client, Request, Response, ResponseBuilderExt, Url};
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware, Middleware, Next};
use std::sync::{Arc, Mutex};

pub type Result<T = (), E = anyhow::Error> = std::result::Result<T, E>;

/// Represents the terminal middleware that responds to a request instead of sending it.
#[derive(Clone)]
pub struct Respond {
    status: StatusCode,
    headers: &'static [(&'static str, &'static str)],
    request: Arc<Mutex<Option<(Method, Url)>>>,
}

impl Respond {
    pub fn new(status: StatusCode, headers: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            status,
            headers,
            request: Default::default(),
        }
    }

    #[allow(dead_code)]
    pub fn client(&self) -> ClientWithMiddleware {
        ClientBuilder::new(Client::new()).with(self.clone()).build()
    }

    #[allow(dead_code)]
    pub fn take(&self) -> (Method, Url) {
        self.request.lock().unwrap().take().expect("a request was not sent")
    }
}

#[async_trait::async_trait]
impl Middleware for Respond {
    async fn handle(
        &self,
        request: Request,
        _extensions: &mut Extensions,
        _next: Next<'_>,
    ) -> reqwest_middleware::Result<Response> {
        let mut response = http::Response::builder().status(self.status).url(request.url().clone());

        for (name, value) in self.headers {
            response = response.header(*name, *value);
        }

        *self.request.lock().unwrap() = Some((request.method().clone(), request.url().clone()));
        Ok(response.body("").unwrap().into())
    }
}

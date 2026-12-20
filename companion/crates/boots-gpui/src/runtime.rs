use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn init() {
    let _ = runtime();
}

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        Runtime::new().expect("failed to create Tokio runtime for boots-client HTTP")
    })
}

/// Run reqwest / hyper futures on Tokio from a GPUI `cx.spawn` task (GPUI is not Tokio).
pub fn block_on<F: Future>(future: F) -> F::Output {
    runtime().block_on(future)
}
//! 后台异步运行时：UI 线程投递任务，结果以回调形式回到 UI 线程执行。

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use tokio::runtime::{Handle, Runtime};

/// 在 UI 线程执行的回调。
pub type Callback = Box<dyn FnOnce(&mut crate::app::App) + Send + 'static>;

pub struct AsyncRuntime {
    dispatcher: Dispatcher,
    results: Mutex<Receiver<Callback>>,
    _runtime: Arc<Runtime>,
}

/// 可克隆的任务投递句柄，可安全地移动到后台任务内。
#[derive(Clone)]
pub struct Dispatcher {
    handle: Handle,
    result_tx: Sender<Callback>,
}

impl Dispatcher {
    /// 在 tokio 运行时中并发执行一个 future。
    pub fn spawn<F>(&self, future: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        self.handle.spawn(future);
    }

    /// 在线程池中执行阻塞任务（下载、解码等）。
    #[allow(dead_code)]
    pub fn blocking<F>(&self, function: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.handle.spawn_blocking(function);
    }

    /// 把一个回调送回 UI 线程。
    pub fn send(&self, callback: Callback) {
        let _ = self.result_tx.send(callback);
    }
}

impl AsyncRuntime {
    pub fn new() -> Self {
        let runtime = Runtime::new().expect("create tokio runtime");
        let (result_tx, results) = mpsc::channel::<Callback>();
        let dispatcher = Dispatcher {
            handle: runtime.handle().clone(),
            result_tx,
        };
        Self {
            dispatcher,
            results: Mutex::new(results),
            _runtime: Arc::new(runtime),
        }
    }

    pub fn dispatcher(&self) -> Dispatcher {
        self.dispatcher.clone()
    }

    /// 取出所有已完成的回调。
    pub fn drain(&self) -> Vec<Callback> {
        let mut out = Vec::new();
        if let Ok(receiver) = self.results.lock() {
            while let Ok(callback) = receiver.try_recv() {
                out.push(callback);
            }
        }
        out
    }
}

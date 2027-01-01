//! 使用专用线程去执行 [`SysAction`] ，原因见 [`SysActionHandler`]

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
};

use crate::{
    Error,
    sys_action::{KeepAwakeType, StatChanged, SysAction, SysActionHandler},
};

pub trait SysThreadTrait: Send + Sync + 'static {
    fn current_keep_awake_type(&self) -> Option<KeepAwakeType>;
}

pub type ActionResult = Result<StatChanged, Error>;

pub const THREAD_NAME: &str = "sys-action-handler-thread";

pub struct SysCommand {
    pub action: SysAction,
    pub reply: Option<Sender<ActionResult>>,
}

/// 多线程环境里使用， [`SysActionHandler`] 在专有线程
///
/// 若协程环境，以 `tokio` 为例
/// - 使用 `tokio::sync::mpsc` 接收任务，使用 `tokio::sync::oneshot` 发送结果
/// - 专有线程内则使用同步方法，协程运行时内使用异步方法
pub struct SysThread {
    tx: Option<Sender<SysCommand>>,
    handle: Option<JoinHandle<()>>,
    inner: Arc<Mutex<SysActionHandler>>,
}

impl SysThread {
    pub fn spawn() -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel::<SysCommand>();
        let sys_action_handler = SysActionHandler::default();
        let inner = Arc::new(Mutex::new(sys_action_handler));
        let inner_cloned = inner.clone();
        let handle = thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || {
                for cmd in rx {
                    let res = { inner_cloned.lock().unwrap().execute(cmd.action) };
                    if let Some(sender) = cmd.reply {
                        let _ = sender.send(res);
                    }
                }
                // rx 结束，所有 Sender 已 drop
            })?;

        Ok(Self {
            tx: Some(tx),
            handle: Some(handle),
            inner,
        })
    }

    /// 通过 [`std::sync::mpsc::channel`] 传递结果
    pub fn send_with_channel(&self, action: SysAction) -> (bool, Receiver<ActionResult>) {
        let (tx, rx) = mpsc::channel::<ActionResult>();
        let send_suc = self.send(SysCommand {
            action,
            reply: Some(tx),
        });
        (send_suc, rx)
    }

    pub fn send_action(&self, action: SysAction) -> bool {
        self.send(SysCommand {
            action,
            reply: None,
        })
    }

    pub fn send(&self, cmd: SysCommand) -> bool {
        self.tx.as_ref().and_then(|tx| tx.send(cmd).ok()).is_some()
    }
}

impl Drop for SysThread {
    fn drop(&mut self) {
        // 主动 drop Sender ，触发专属线程中的 `for-in rx` 循环结束
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl SysThreadTrait for SysThread {
    fn current_keep_awake_type(&self) -> Option<KeepAwakeType> {
        self.inner.lock().unwrap().current_keep_awake_type()
    }
}

//! 使用专用线程去执行 [`SysAction`] ，原因见 [`SysActionHandler`]

use std::{
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
};

use crate::{
    Error,
    sys_action::{SysAction, SysActionHandler},
};

pub type ActionResult = Result<(), Error>;
pub type ReplyFn = Box<dyn FnOnce(ActionResult) + Send + 'static>;

pub const THREAD_NAME: &str = "sys-action-handler-thread";

pub struct SysCommand {
    pub action: SysAction,
    pub reply: Option<ReplyFn>,
}

pub struct SysThread {
    tx: Option<Sender<SysCommand>>,
    handle: Option<JoinHandle<()>>,
}

impl SysThread {
    pub fn spawn() -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel::<SysCommand>();
        let handle = thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || {
                let mut sys_action_handler = SysActionHandler::default();

                for cmd in rx {
                    let res = sys_action_handler.execute(cmd.action);
                    if let Some(reply) = cmd.reply {
                        reply(res);
                    }
                }
                // rx 结束，所有 Sender 已 drop
            })?;

        Ok(Self {
            tx: Some(tx),
            handle: Some(handle),
        })
    }

    /// 用 [`std::sync::mpsc::channel`] 或 `tokio::sync::oneshot::channel` 下游自己选择
    pub fn send_with_reply(&self, action: SysAction, reply: ReplyFn) -> bool {
        self.send(SysCommand {
            action,
            reply: Some(reply),
        })
    }

    pub fn send_action(&self, action: SysAction) -> bool {
        self.send(SysCommand {
            action,
            reply: None,
        })
    }

    fn send(&self, cmd: SysCommand) -> bool {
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

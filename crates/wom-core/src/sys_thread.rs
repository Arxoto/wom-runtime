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
    sys_action::{KeepAwakeType, StatChanged, SysAction, SysActionHandler, SysKeepAwakeHandler},
};

pub type ActionResult = Result<StatChanged, Error>;

pub const THREAD_NAME: &str = "sys-action-handler-thread";

pub struct SysCommand {
    pub action: SysAction,
    pub reply: Option<Sender<ActionResult>>,
}

/// 多线程环境里使用， [`SysActionHandler`] 在专有线程
///
/// 若异步环境，由于 [`SysThread`] 持有 [`JoinHandle`] 无法 clone ，这导致并发访问时必须加锁，
/// 而 lock 期间不应 await 所以 [`SysThread`] 本身无法真正实现异步。
/// 间接方案是放到 Tokio spawn_blocking 线程中去执行。
///
/// 若想要实现真正的异步，则参考 Actor 模型，拆分 [`SysHandle`] 作为 [`SysThread`] 的句柄。
/// 执行过程：在 lock 作用域中拿到 [`SysHandle`] ，然后在外面 await 拿到结果，但这样就失去了统一门面。
/// 虽然没有实现异步，但是仍然选择拆分出 [`SysHandle`] ，让 [`JoinHandle`] 能够被主动 join
///
/// 异步 Actor 模型实现，以 `tokio` 为例
/// - 使用 `tokio::sync::mpsc` 接收任务，使用 `tokio::sync::oneshot` 发送结果
/// - 专有线程内则使用同步方法，异步运行时内使用异步方法
pub struct SysThread {
    join_handle: JoinHandle<()>,
}

#[derive(Clone)]
pub struct SysHandle {
    /// 用于给 [`SysThread`] 发送命令
    tx: Sender<SysCommand>,
    /// 锁性能比 mpsc 更好，因此对于只读函数可以用他
    sys_handler: Arc<Mutex<SysActionHandler>>,
}

impl SysThread {
    pub fn spawn() -> std::io::Result<(SysThread, SysHandle)> {
        let (tx, rx) = mpsc::channel::<SysCommand>();
        let sys_handler = Arc::new(Mutex::new(SysActionHandler::default()));
        let handler = sys_handler.clone();
        let join_handle =
            thread::Builder::new()
                .name(THREAD_NAME.to_string())
                .spawn(move || {
                    for cmd in rx {
                        let res = { handler.lock().unwrap().execute(cmd.action) };
                        if let Some(sender) = cmd.reply {
                            let _ = sender.send(res);
                        }
                    }
                    // all tx dropped , for-in rx loop finished
                })?;

        Ok((SysThread { join_handle }, SysHandle { tx, sys_handler }))
    }

    /// 应该手动调用，不再 drop 里执行 join （阻塞线程，在 async 环境下会引发问题）
    pub fn join(self) -> std::thread::Result<()> {
        self.join_handle.join()
    }
}

impl SysHandle {
    /// 通过 [`std::sync::mpsc::channel`] 传递结果
    pub fn send_action_reply(&self, action: SysAction) -> Option<Receiver<ActionResult>> {
        let (tx, rx) = mpsc::channel::<ActionResult>();
        let send_suc = self.send(SysCommand {
            action,
            reply: Some(tx),
        });
        if send_suc { Some(rx) } else { None }
    }

    pub fn send_action(&self, action: SysAction) -> bool {
        self.send(SysCommand {
            action,
            reply: None,
        })
    }

    pub fn send(&self, cmd: SysCommand) -> bool {
        self.tx.send(cmd).is_ok()
    }
}

impl SysKeepAwakeHandler for SysHandle {
    fn get_keep_awake_type(&self) -> Option<KeepAwakeType> {
        self.sys_handler.lock().unwrap().current_keep_awake_type()
    }
}

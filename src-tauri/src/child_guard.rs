//! Own the Xray subprocess with a dedicated process group.
//!
//! Windows used a Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so that a
//! force-killed client could not orphan the engine. Linux has no equivalent
//! handle, so every engine is started in its own process group
//! (`process_group(0)` at spawn, which also covers a `pkexec` wrapper and its
//! privileged child) and this guard kills that whole group when it is dropped.
//! `attach` fails closed when the child is *not* a group leader, because a
//! `kill(-pid)` on a shared group would either miss the engine or hit the
//! desktop session's own group.

use std::process::Child;

pub struct ChildJob {
    pgid: libc::pid_t,
}

impl ChildJob {
    pub fn attach(child: &Child) -> Result<Self, String> {
        let pid = child.id();
        if pid == 0 {
            return Err("Не удалось определить процесс VPN.".into());
        }
        // SAFETY: getpgid only reads the process group of a live child we own.
        let pgid = unsafe { libc::getpgid(pid as libc::pid_t) };
        if pgid != pid as libc::pid_t {
            return Err("Не удалось изолировать процесс VPN от приложения.".into());
        }
        Ok(Self { pgid })
    }
}

impl Drop for ChildJob {
    fn drop(&mut self) {
        // SAFETY: this pid is a process group we created for one engine; the
        // signal is scoped to that group and ignores a group that already exited.
        unsafe {
            libc::kill(-self.pgid, libc::SIGKILL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::process::CommandExt, process::Command, thread, time::Duration};

    #[test]
    fn closing_the_guard_terminates_the_tracked_process_group() {
        // Real process semantics, not a mocked contract: an unexpectedly
        // terminated Tauri process drops exactly this guard.
        let mut child = Command::new("/bin/sh")
            .args(["-c", "sleep 30"])
            .process_group(0)
            .spawn()
            .expect("Linux must launch a harmless idle test child");
        let guard = match ChildJob::attach(&child) {
            Ok(guard) => guard,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("Cannot enforce fail-closed process supervision: {error}");
            }
        };
        drop(guard);
        for _ in 0..60 {
            if child.try_wait().expect("read child exit").is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("Closing the process-group guard did not terminate the child process");
    }

    #[test]
    fn a_child_outside_its_own_group_is_rejected() {
        // The desktop's children inherit the session group; supervising them
        // with `kill(-pid)` would be both useless and dangerous.
        let mut child = Command::new("/bin/sh")
            .args(["-c", "sleep 1"])
            .spawn()
            .expect("Linux must launch a harmless idle test child");
        let rejected = ChildJob::attach(&child).is_err();
        let _ = child.kill();
        let _ = child.wait();
        assert!(rejected);
    }
}

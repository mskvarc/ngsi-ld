//! What an accept that failed means for the socket serving.

use std::io::{self, ErrorKind};

/// How many accepts in a row may fail as [`Connection`](AcceptFailure::Connection) failures with the socket accepting
/// again at once; once more than that many have failed, it yields to the runtime before each further accept.
const CONNECTION_FAILURES: u32 = 64;

/// What an accept that failed means for the socket serving.
///
/// On Unix an error is read by its error number where accept(2) gives that number a meaning of its own, and otherwise
/// by its [`ErrorKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AcceptFailure {
    /// The socket accepts no connection any more: it is not listening (`EINVAL`), or it is no open socket (`EBADF`,
    /// `ENOTSOCK`), or the address the accept was given is not one the process can write to (`EFAULT`), or the error
    /// is of the kind `InvalidInput` or `Unsupported`. Serving ends with the error.
    Unusable,
    /// The connection being accepted failed, and only it: an error pending on the connection that accept(2) says to
    /// accept again after (`EPROTO`, `ENOPROTOOPT`, `EHOSTDOWN`, `EOPNOTSUPP`, and on Linux and Android `ENONET`,
    /// `ENOSR`, `ESOCKTNOSUPPORT` and `EPROTONOSUPPORT`), or an error of the kind `ConnectionAborted`,
    /// `ConnectionRefused`, `ConnectionReset`, `HostUnreachable`, `Interrupted`, `NetworkDown`, `NetworkUnreachable`,
    /// `PermissionDenied` or `TimedOut`. The socket accepts the next one at once, or, after more than
    /// [`CONNECTION_FAILURES`] of them in a row, once it has yielded to the runtime.
    Connection,
    /// Any other error, such as the process or the system running out of file descriptors (`EMFILE`, `ENFILE`),
    /// buffers (`ENOBUFS`) or memory (`ENOMEM`). The socket accepts again once one of its connections has ended and
    /// freed what it held; with no connection open, serving ends with the error.
    Shortage,
}

impl AcceptFailure {
    /// What `error`, the error of an accept, means for the socket.
    pub(super) fn of(error: &io::Error) -> AcceptFailure {
        #[cfg(unix)]
        if let Some(failure) = error.raw_os_error().and_then(AcceptFailure::of_errno) {
            return failure;
        }
        AcceptFailure::of_kind(error.kind())
    }

    /// What the error number `errno` means where accept(2) gives it a meaning of its own, and `None` for any other.
    #[cfg(unix)]
    const fn of_errno(errno: i32) -> Option<AcceptFailure> {
        match errno {
            libc::EINVAL | libc::EBADF | libc::ENOTSOCK | libc::EFAULT => Some(AcceptFailure::Unusable),
            libc::EPROTO | libc::ENOPROTOOPT | libc::EHOSTDOWN | libc::EOPNOTSUPP => Some(AcceptFailure::Connection),
            #[cfg(any(
                target_os = "android",
                all(target_os = "linux", any(target_env = "gnu", target_env = "musl", target_env = "ohos")),
                all(
                    target_os = "linux",
                    target_env = "uclibc",
                    any(target_arch = "arm", target_arch = "mips", target_arch = "mips64")
                )
            ))]
            libc::ENONET | libc::ENOSR | libc::ESOCKTNOSUPPORT | libc::EPROTONOSUPPORT => Some(AcceptFailure::Connection),
            _other => None,
        }
    }

    /// What an error of `kind` means.
    const fn of_kind(kind: ErrorKind) -> AcceptFailure {
        if matches!(kind, ErrorKind::InvalidInput | ErrorKind::Unsupported) {
            AcceptFailure::Unusable
        } else if matches!(
            kind,
            ErrorKind::ConnectionAborted
                | ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::HostUnreachable
                | ErrorKind::Interrupted
                | ErrorKind::NetworkDown
                | ErrorKind::NetworkUnreachable
                | ErrorKind::PermissionDenied
                | ErrorKind::TimedOut
        ) {
            AcceptFailure::Connection
        } else {
            AcceptFailure::Shortage
        }
    }
}

/// When the socket accepts again after a [`Connection`](AcceptFailure::Connection) failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Retry {
    /// At once.
    AtOnce,
    /// Once it has yielded to the runtime, so that the other tasks of the runtime run.
    AfterYield,
}

/// The accepts of a socket that failed as [`Connection`](AcceptFailure::Connection) failures since it last accepted a
/// connection.
///
/// Once more than [`CONNECTION_FAILURES`] of them in a row have failed, the socket yields to the runtime before each
/// further accept, until an accept succeeds.
#[derive(Debug, Default)]
pub(super) struct FailureStreak {
    /// How many accepts failed in a row as connection failures, up to [`CONNECTION_FAILURES`].
    connection_failures: u32,
}

impl FailureStreak {
    /// Ends the streak: an accept succeeded.
    pub(super) const fn accepted(&mut self) {
        self.connection_failures = 0;
    }

    /// Counts an accept that failed as a connection failure, and says when the socket accepts again.
    pub(super) const fn connection_failed(&mut self) -> Retry {
        if self.connection_failures >= CONNECTION_FAILURES {
            Retry::AfterYield
        } else {
            self.connection_failures += 1;
            Retry::AtOnce
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::listener::accept::{AcceptFailure, CONNECTION_FAILURES, FailureStreak, Retry};
    use pretty_assertions::assert_eq;
    use std::io::{self, ErrorKind};

    #[test]
    fn an_error_of_the_invalid_input_or_unsupported_kind_makes_the_socket_unusable() {
        for kind in [ErrorKind::InvalidInput, ErrorKind::Unsupported] {
            assert_eq!(AcceptFailure::of(&io::Error::from(kind)), AcceptFailure::Unusable, "{kind:?}");
        }
    }

    #[test]
    fn an_error_of_a_kind_that_loses_a_connection_concerns_that_connection() {
        let kinds = [
            ErrorKind::ConnectionAborted,
            ErrorKind::ConnectionRefused,
            ErrorKind::ConnectionReset,
            ErrorKind::HostUnreachable,
            ErrorKind::Interrupted,
            ErrorKind::NetworkDown,
            ErrorKind::NetworkUnreachable,
            ErrorKind::PermissionDenied,
            ErrorKind::TimedOut,
        ];
        for kind in kinds {
            assert_eq!(AcceptFailure::of(&io::Error::from(kind)), AcceptFailure::Connection, "{kind:?}");
        }
    }

    #[test]
    fn an_error_of_any_other_kind_is_a_shortage() {
        for kind in [ErrorKind::OutOfMemory, ErrorKind::Other, ErrorKind::QuotaExceeded] {
            assert_eq!(AcceptFailure::of(&io::Error::from(kind)), AcceptFailure::Shortage, "{kind:?}");
        }
    }

    /// Asserts that an accept failing with each of `errnos` is `failure`.
    #[cfg(unix)]
    fn assert_errnos(errnos: &[i32], failure: AcceptFailure) {
        for &errno in errnos {
            assert_eq!(AcceptFailure::of(&io::Error::from_raw_os_error(errno)), failure, "{errno}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_accept_on_a_socket_that_is_not_listening_or_not_an_open_socket_or_with_a_bad_address_makes_it_unusable() {
        assert_errnos(&[libc::EINVAL, libc::EBADF, libc::ENOTSOCK, libc::EFAULT], AcceptFailure::Unusable);
    }

    #[cfg(unix)]
    #[test]
    fn a_network_or_protocol_error_pending_on_the_connection_concerns_that_connection() {
        assert_errnos(
            &[
                libc::ECONNABORTED,
                libc::ECONNREFUSED,
                libc::ECONNRESET,
                libc::EHOSTUNREACH,
                libc::ENETDOWN,
                libc::ENETUNREACH,
                libc::ETIMEDOUT,
                libc::EPROTO,
                libc::ENOPROTOOPT,
                libc::EHOSTDOWN,
                libc::EOPNOTSUPP,
            ],
            AcceptFailure::Connection,
        );
    }

    #[cfg(any(
        target_os = "android",
        all(target_os = "linux", any(target_env = "gnu", target_env = "musl", target_env = "ohos")),
        all(
            target_os = "linux",
            target_env = "uclibc",
            any(target_arch = "arm", target_arch = "mips", target_arch = "mips64")
        )
    ))]
    #[test]
    fn a_connection_whose_host_left_the_network_or_whose_protocol_failed_concerns_that_connection() {
        assert_errnos(
            &[libc::ENONET, libc::ENOSR, libc::ESOCKTNOSUPPORT, libc::EPROTONOSUPPORT],
            AcceptFailure::Connection,
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_connection_a_firewall_refused_or_an_interrupted_accept_concerns_that_connection() {
        assert_errnos(&[libc::EPERM, libc::EACCES, libc::EINTR], AcceptFailure::Connection);
    }

    #[cfg(unix)]
    #[test]
    fn running_out_of_file_descriptors_buffers_or_memory_is_a_shortage() {
        assert_errnos(&[libc::EMFILE, libc::ENFILE, libc::ENOBUFS, libc::ENOMEM], AcceptFailure::Shortage);
    }

    /// A streak of `failures` connection failures in a row, each retried at once.
    fn streak_of(failures: u32) -> FailureStreak {
        let mut streak = FailureStreak::default();
        for _ in 0..failures {
            assert_eq!(streak.connection_failed(), Retry::AtOnce);
        }
        streak
    }

    #[test]
    fn connection_failures_in_a_row_past_the_bound_are_retried_after_a_yield_until_an_accept_succeeds() {
        let mut streak = streak_of(CONNECTION_FAILURES);
        assert_eq!(streak.connection_failed(), Retry::AfterYield);
        assert_eq!(streak.connection_failed(), Retry::AfterYield);
        streak.accepted();
        assert_eq!(streak.connection_failed(), Retry::AtOnce);
    }

    #[test]
    fn an_accept_that_succeeds_starts_the_count_again() {
        let mut streak = streak_of(CONNECTION_FAILURES - 1);
        streak.accepted();
        for _ in 0..CONNECTION_FAILURES {
            assert_eq!(streak.connection_failed(), Retry::AtOnce);
        }
        assert_eq!(streak.connection_failed(), Retry::AfterYield);
    }
}

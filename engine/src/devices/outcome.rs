use crate::outcome::Outcome;

/// What one look at adb found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// How many devices are connected now.
    pub count: usize,
}

/// A wireless connection attempt. The hints let a front end explain what
/// happened in its own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectResult {
    pub outcome: Outcome,
    /// The first attempt failed, so the stale entry was dropped and it tried again.
    pub retried: bool,
    /// The failure looks like a port that changed since the last time.
    pub stale_port_hint: bool,
}

/// A wireless pairing attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairResult {
    pub outcome: Outcome,
    /// adb gave up mid-handshake, which usually means a wrong or expired code.
    pub protocol_fault: bool,
}

/// adb's two ways of saying it could not reach the other end.
pub(crate) fn is_connection_failure(message: &str) -> bool {
    message.contains("failed to connect") || message.contains("cannot connect")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_connection_failures_are_recognised() {
        assert!(is_connection_failure(
            "failed to connect to '192.168.1.20:5555'"
        ));
        assert!(is_connection_failure(
            "cannot connect to 192.168.1.20:5555: Connection refused"
        ));
        assert!(!is_connection_failure("connected to 192.168.1.20:5555"));
        assert!(!is_connection_failure("connection timed out"));
    }
}

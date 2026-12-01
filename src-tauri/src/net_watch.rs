// Physical network surveillance for the native tunnel watchdog.
//
// Android reacts to a network switch through ConnectivityManager: a new Wi-Fi
// or cellular link triggers an immediate route probe instead of waiting for the
// next scheduled ping. Linux has no listener here, so the client asks the
// kernel routing table which interface would carry public traffic, once per
// watchdog tick (2 s). The interface index changes when the user switches from
// Wi-Fi to Ethernet, connects to a different Wi-Fi network, or loses the link.
//
// Only the numeric index is observed: no interface names, IP addresses or
// gateways leave this module, and nothing here changes OS configuration.

/// What changed between two samples of the physical default path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkEvent {
    /// Same interface (or still offline): nothing to do.
    Unchanged,
    /// A different interface now carries public traffic.
    Changed,
    /// The public path disappeared.
    Lost,
    /// A public path exists again after being absent.
    Restored,
}

/// Classifies a transition between two interface samples. `None` means the
/// kernel reported no route to the public internet.
pub fn classify(previous: Option<u32>, current: Option<u32>) -> NetworkEvent {
    match (previous, current) {
        (None, None) => NetworkEvent::Unchanged,
        (None, Some(_)) => NetworkEvent::Restored,
        (Some(_), None) => NetworkEvent::Lost,
        (Some(previous), Some(current)) if previous == current => NetworkEvent::Unchanged,
        (Some(_), Some(_)) => NetworkEvent::Changed,
    }
}

/// Should the watchdog probe the tunnel right away for this transition?
pub fn requires_immediate_probe(event: NetworkEvent) -> bool {
    matches!(
        event,
        NetworkEvent::Changed | NetworkEvent::Restored | NetworkEvent::Lost
    )
}

mod sys {
    /// `ip` lives in sbin, which a desktop session's PATH often omits.
    fn ip_binary() -> &'static str {
        ["/usr/sbin/ip", "/sbin/ip", "/usr/bin/ip", "/bin/ip"]
            .into_iter()
            .find(|candidate| std::path::Path::new(candidate).is_file())
            .unwrap_or("ip")
    }

    pub fn best_interface() -> Option<u32> {
        // 1.1.1.1 is a public destination that never resolves to a local
        // subnet, so the answer is the route to the internet rather than a VPN
        // adapter's own on-link route. `ip route get` prints the decision the
        // kernel would make without transmitting a packet.
        let output = std::process::Command::new(ip_binary())
            .args(["-o", "route", "get", "1.1.1.1"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut tokens = text.split_whitespace();
        let device = tokens
            .find(|token| *token == "dev")
            .and_then(|_| tokens.next())?;
        let name = std::ffi::CString::new(device).ok()?;
        // SAFETY: if_nametoindex only reads an interface name we just parsed.
        let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
        (index != 0).then_some(index)
    }
}

/// Interface index currently used for public traffic, if any.
pub fn current_interface_index() -> Option<u32> {
    sys::best_interface()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_samples_are_not_events() {
        assert_eq!(classify(Some(12), Some(12)), NetworkEvent::Unchanged);
        assert_eq!(classify(None, None), NetworkEvent::Unchanged);
    }

    #[test]
    fn adapter_switch_is_a_change() {
        assert_eq!(classify(Some(12), Some(27)), NetworkEvent::Changed);
        assert_eq!(classify(Some(27), Some(12)), NetworkEvent::Changed);
    }

    #[test]
    fn offline_and_back_is_lost_then_restored() {
        assert_eq!(classify(Some(12), None), NetworkEvent::Lost);
        assert_eq!(classify(None, Some(12)), NetworkEvent::Restored);
    }

    #[test]
    fn every_real_transition_forces_an_immediate_probe() {
        assert!(requires_immediate_probe(NetworkEvent::Changed));
        assert!(requires_immediate_probe(NetworkEvent::Lost));
        assert!(requires_immediate_probe(NetworkEvent::Restored));
        assert!(!requires_immediate_probe(NetworkEvent::Unchanged));
    }

    #[test]
    fn sampling_never_panics_without_a_public_route() {
        // The sandbox may have no default route; the call must stay total.
        let _ = current_interface_index();
    }
}
